// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { notifyManager, QueryClient, useQuery } from "@tanstack/react-query";
import { plural } from "./format";
import {
  type AppError,
  api,
  asError,
  type Case,
  type Changed,
  type Code,
  type CodeSet,
  type Finding,
  type Imported,
  type Info,
  type Memo,
  type Op,
  type Place,
  type Progress,
  type ProjectView,
  type SourceView,
  type User,
  type Wanted,
} from "./ipc";
import { enter, jump, say, set, show, ui } from "./store";

// Told in the same turn, so a changed setting never flickers back to its old state.
notifyManager.setScheduler(queueMicrotask);
export const client = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: Number.POSITIVE_INFINITY,
      retry: false,
      refetchOnWindowFocus: false,
      networkMode: "always",
    },
  },
});

export const useInfo = () => useQuery({ queryKey: ["info"], queryFn: api.info }).data as Info;
export const useLibrary = () => useQuery({ queryKey: ["library"], queryFn: api.library });
export const useProject = () =>
  useQuery({ queryKey: ["p", "project"], queryFn: api.project, placeholderData: (d) => d })
    .data as ProjectView;
export const projectNow = () => client.getQueryData<ProjectView>(["p", "project"]);
export const useSource = (id: string | null) =>
  useQuery({
    queryKey: ["p", "source", id],
    queryFn: () => api.source(id as string),
    enabled: !!id,
    placeholderData: (d) => (d?.source.id === id ? d : undefined),
  });

/** Everything that depends on the project is read again. It is all local and fast. */
export const refresh = () => client.invalidateQueries({ queryKey: ["p"] });

export function fail(e: unknown) {
  const error = asError(e);
  if (error.kind !== "cancelled") say(error.message, { error });
}

/** The text view hands over unsaved typing before anything else happens. */
let flush: (() => Promise<unknown>) | null = null;
export const onFlush = (f: typeof flush) => {
  flush = f;
};
export const settle = async () => {
  await flush?.();
};

/** Steps that a reader of the study may ask about. */
const DECISIONS = new Set<Op["op"]>(["mergeCodes", "splitCode", "deleteCodes", "recode"]);

type Told = string | ((c: Changed) => string);
let queue: Promise<unknown> = Promise.resolve();
/**
 * One undoable step. `told` is the sentence for the status bar, empty for no message.
 * Steps run one after the other. A step given as a function is made from the state the step
 * before it has left, so two quick edits of one thing never undo each other.
 */
export function run(op: Op | (() => Op | null), told?: Told): Promise<Changed | null> {
  // Typing is handed over inside other steps, so it must not wait behind them.
  if (typeof op !== "function" && op.op === "editText") return perform(op, told);
  const next = queue.then(() => perform(op, told));
  queue = next;
  return next;
}
async function perform(step: Op | (() => Op | null), told?: Told): Promise<Changed | null> {
  try {
    if (typeof step === "function" || step.op !== "editText") await settle();
    const op = typeof step === "function" ? step() : step;
    if (!op) return null;
    const c = await api.mutate(op);
    await refresh();
    const text = typeof told === "function" ? told(c) : told;
    if (text) say(text, { undo: true, reason: !!op && DECISIONS.has(op.op) });
    return c;
  } catch (e) {
    fail(e);
    return null;
  }
}

const latest = <T extends { id: string }>(list: T[] | undefined, id: string, change: Partial<T>) => {
  const old = list?.find((x) => x.id === id);
  return old ? { ...old, ...change } : null;
};
export const editCode = (id: string, change: Partial<Code>, told?: Told) =>
  run(() => {
    const code = latest(projectNow()?.codes, id, change);
    return code && { op: "updateCode", code };
  }, told);
export const editMemo = (id: string, change: Partial<Memo>) =>
  run(() => {
    const memo = latest(projectNow()?.memos, id, change);
    return memo && { op: "saveMemo", memo };
  });
export const editFinding = (id: string, change: Partial<Finding>) =>
  run(() => {
    const finding = latest(projectNow()?.findings, id, change);
    return finding && { op: "saveFinding", finding };
  });
export const editSet = (id: string, change: Partial<CodeSet>) =>
  run(() => {
    const set = latest(projectNow()?.sets, id, change);
    return set && { op: "saveSet", set };
  });
export const editCase = (id: string, change: Partial<Case>) =>
  run(() => {
    const c = latest(projectNow()?.cases, id, change);
    return c && { op: "saveCase", case: c };
  });
export const editUser = (id: string, change: Partial<User>) =>
  run(() => {
    const user = latest(projectNow()?.users, id, change);
    return user && { op: "saveUser", user };
  });
export const editSource = (id: string, change: { name?: string; description?: string }) =>
  run(() => {
    const s = latest(projectNow()?.sources, id, change);
    return s && { op: "updateSource", id, name: s.name, description: s.description };
  });
export const editProject = (change: { name?: string; description?: string }) =>
  run(() => {
    const p = projectNow()?.project;
    return p ? { op: "updateProject", name: p.name, description: p.description, ...change } : null;
  });

export async function history(which: "undo" | "redo") {
  try {
    await queue;
    await settle();
    const label = await api[which]();
    await refresh();
    say(label ? `${which === "undo" ? "Undid" : "Redid"}: ${label}` : `Nothing to ${which}.`);
  } catch (e) {
    fail(e);
  }
}

/** Work with progress in the status bar and a Cancel button. */
export async function work<T>(
  what: string,
  f: (job: string, tick: (p: Progress) => void) => Promise<T>,
): Promise<T | null> {
  const id = crypto.randomUUID();
  set({ job: { id, what, at: null } });
  try {
    return await f(id, (p) => ui().job?.id === id && set({ job: { id, what: p.what || what, at: p.at } }));
  } catch (e) {
    const error: AppError = asError(e);
    if (error.kind === "cancelled") say("Cancelled. Nothing was changed.");
    else fail(e);
    return null;
  } finally {
    if (ui().job?.id === id) set({ job: null });
  }
}

export const saveSettings = async (change: Partial<Info["settings"]>) => {
  const info = client.getQueryData<Info>(["info"]);
  if (!info) return;
  const settings = { ...info.settings, ...change };
  client.setQueryData<Info>(["info"], { ...info, settings });
  try {
    await api.saveSettings(settings);
  } catch (e) {
    client.setQueryData(["info"], info);
    fail(e);
  }
};

/** Shows a project that Rust has opened. */
export async function opened(id: string) {
  await ready(id);
  await client.invalidateQueries({ queryKey: ["info"] });
}
/** Reads the open project. Does not touch the info query, which calls this at the start. */
export async function ready(id: string) {
  client.removeQueries({ queryKey: ["p"] });
  enter(id);
  await client.prefetchQuery({ queryKey: ["p", "project"], queryFn: api.project });
  const p = projectNow();
  const at = ui().sourceId;
  if (!p?.sources.some((s) => s.id === at)) set({ sourceId: p?.sources[0]?.id ?? null });
}
export async function openProject(id: string) {
  try {
    await api.openProject(id);
    await opened(id);
  } catch (e) {
    fail(e);
  }
}
export async function leaveProject() {
  try {
    await settle();
    await api.closeProject();
  } catch (e) {
    fail(e);
  }
  enter(null);
  await client.invalidateQueries({ queryKey: ["library"] });
  await client.invalidateQueries({ queryKey: ["info"] });
  client.removeQueries({ queryKey: ["p"] });
}
export async function openSample() {
  const id = await work("Preparing the sample study", api.createSample);
  if (id) await opened(id);
}

export async function importProject(path?: string) {
  const from = path ?? (await api.pickFiles("qdpx").catch((e) => (fail(e), [])))[0];
  if (!from) return;
  const done = await work("Reading the project", (job, tick) => api.importProject(from, job, tick));
  if (!done) return;
  await opened(done.id);
  const r = done.report;
  show({
    type: "report",
    title: "Project imported",
    lines: [
      `${r.origin ? `Made with ${r.origin}. ` : ""}${plural(r.sources, "source")}, ${plural(r.codes, "code")}, ${plural(r.codings, "coding")}, ${plural(r.memos, "memo")} and ${plural(r.cases, "case")} came over.`,
    ],
    problems: r.notes,
  });
}
export async function exportProject() {
  const p = projectNow();
  if (!p) return;
  await settle();
  const to = await api.pickSave("qdpx", `${p.project.name}.qdpx`).catch((e) => (fail(e), null));
  if (!to) return;
  const r = await work("Writing the project", (job, tick) => api.exportProject(to, job, tick));
  if (!r) return;
  if (r.notes.length)
    show({
      type: "report",
      title: "Project exported",
      lines: [`${plural(r.sources, "source")} and ${plural(r.codings, "coding")} were written.`],
      problems: r.notes,
    });
  say("Project exported for NVivo, ATLAS.ti, MAXQDA and others.", { path: to });
}

function tellImport(r: Imported) {
  if (r.ids.length) set({ view: "read", sourceId: r.ids[0], selected: null });
  if (r.notes.length || r.problems.length)
    show({
      type: "report",
      title: r.ids.length ? "Sources added" : "Nothing was added",
      lines: [
        ...(r.ids.length ? [`${plural(r.ids.length, "source was", "sources were")} added.`] : []),
        ...r.notes,
      ],
      problems: r.problems.map((p) => `${p.file}: ${p.message}${p.hint ? ` ${p.hint}` : ""}`),
    });
  else say(`${plural(r.ids.length, "source")} added.`, { undo: true });
}
export async function addSources(paths?: string[]) {
  const list = paths ?? (await api.pickFiles("sources", true).catch((e) => (fail(e), [])));
  if (!list.length) return;
  await settle();
  const r = await work("Reading files", (job, tick) => api.importSources(list, job, tick));
  if (!r) return;
  await refresh();
  tellImport(r);
}

export async function saveReport(wanted: Wanted, name: string, kind = "report") {
  await settle();
  const to = await api.pickSave(kind, name).catch((e) => (fail(e), null));
  if (!to) return;
  try {
    await api.saveReport(wanted, to);
    say("Report saved.", { path: to });
  } catch (e) {
    fail(e);
  }
}

/** Codes a passage and says what happened. */
export async function applyCodes(place: Place, codeIds: string[], newCode?: string, newParent?: string) {
  const names = codeIds.map((id) => projectNow()?.codes.find((c) => c.id === id)?.name);
  const done = await run(
    { op: "addCodings", place, codeIds, newCode: newCode ?? null, newParent: newParent ?? null },
    (c) =>
      c.count
        ? `Coded as ${[...names, newCode].filter(Boolean).join(", ")}.`
        : "That passage already has this code.",
  );
  // The first id is the passage, so the side panel can show it.
  if (done?.id) set({ selected: done.id });
  return done;
}

export const goTo = (view: SourceView["source"]["id"], selection?: string) => jump(view, { id: selection });

export async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    say("Copied.");
  } catch {
    say("The clipboard is in use by another program. Try again.");
  }
}
