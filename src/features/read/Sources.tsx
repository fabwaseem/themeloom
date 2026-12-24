// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { FileAudio, FilePdf, FileText, FileVideo, Image, Plus, WarningCircle } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { ContextMenu, cx, Draft, DropMenu, IconButton, type Item } from "@/components/ui";
import {
  addSources,
  editSet,
  editSource,
  fail,
  refresh,
  run,
  saveReport,
  settle,
  useProject,
  work,
} from "@/lib/actions";
import { carry, dropTarget, useDrag } from "@/lib/drag";
import { api, type SourceCard } from "@/lib/ipc";
import { isDelete } from "@/lib/platform";
import { emptyQuery, say, set, show, ui, useUi } from "@/lib/store";

const ICONS = { text: FileText, pdf: FilePdf, image: Image, audio: FileAudio, video: FileVideo };
export const SourceIcon = ({ kind }: { kind: SourceCard["kind"] }) => {
  const I = ICONS[kind] ?? FileText;
  return <I size={15} className="shrink-0 text-ink-2" />;
};

export async function attach(id: string) {
  const [path] = await api.pickFiles("transcript").catch((e) => (fail(e), []));
  if (!path) return;
  try {
    await settle();
    const notes = await api.attachTranscript(id, path);
    await refresh();
    if (notes.length) show({ type: "report", title: "Transcript added", lines: notes });
    else say("Transcript added.", { undo: true });
  } catch (e) {
    fail(e);
  }
}
export async function relink(s: Pick<SourceCard, "id" | "kind" | "name">) {
  const [path] = await api.pickFiles(s.kind).catch((e) => (fail(e), []));
  if (!path) return;
  const ok = await work("Reading the file", (job, tick) =>
    api.relink(s.id, path, job, tick).then(() => true),
  );
  if (!ok) return;
  await refresh();
  say(`“${s.name}” uses the file you chose.`);
}
export const removeSource = (s: SourceCard) => {
  if (ui().sourceId === s.id) set({ sourceId: null, selected: null });
  void run({ op: "deleteSources", ids: [s.id] }, `“${s.name}” and its codings removed.`);
};

export function useSourceMenu() {
  const p = useProject();
  return (s: SourceCard, rename?: () => void): Item[] => {
    const groups = p.sets.filter((g) => g.kind === "group");
    const media = s.kind === "audio" || s.kind === "video";
    return [
      !!rename && { label: "Rename", keys: "F2", run: rename },
      {
        label: "Cases",
        disabled: !p.cases.length,
        items: p.cases.map((c) => {
          const link = p.caseLinks.find((l) => l.caseId === c.id && l.sourceId === s.id && !l.selectionId);
          return {
            label: c.name,
            checked: !!link,
            run: () =>
              void run(
                link
                  ? { op: "unlinkCase", ids: [link.id] }
                  : { op: "linkCase", caseId: c.id, sourceId: s.id, place: null },
              ),
          };
        }),
      },
      {
        label: "Groups",
        items: [
          ...groups.map((g) => {
            const on = g.members.some((m) => m.id === s.id);
            return {
              label: g.name,
              checked: on,
              run: () =>
                void run({ op: "setMember", setId: g.id, member: { kind: "source", id: s.id }, on: !on }),
            };
          }),
          null,
          {
            label: "New group with this source",
            run: () =>
              void run(
                {
                  op: "saveSet",
                  set: {
                    id: "",
                    name: `Group ${groups.length + 1}`,
                    description: "",
                    kind: "group",
                    sort: p.sets.length,
                    members: [{ kind: "source", id: s.id }],
                  },
                },
                "Group added. Rename it in the source list.",
              ),
          },
        ],
      },
      s.rev !== null && {
        label: "Link speakers to cases…",
        run: () => show({ type: "speakers", sourceId: s.id }),
      },
      s.rev !== null && {
        label: "Replace names…",
        run: () => {
          set({ sourceId: s.id });
          show({ type: "names" });
        },
      },
      null,
      media && s.rev === null && { label: "Add a transcript file…", run: () => void attach(s.id) },
      media &&
        s.rev === null && {
          label: "Type a transcript here",
          run: () => void run({ op: "addText", sourceId: s.id }),
        },
      s.kind !== "text" && { label: "Find the file again…", run: () => void relink(s) },
      {
        label: "Save its quotes as a document…",
        disabled: !s.codings,
        run: () =>
          void saveReport(
            { kind: "quotes", query: { ...emptyQuery, filter: { ...emptyQuery.filter, sources: [s.id] } } },
            `${s.name} quotes`,
          ),
      },
      null,
      { label: "Remove", danger: true, run: () => removeSource(s) },
    ];
  };
}

export function Sources() {
  const p = useProject();
  const at = useUi((s) => s.sourceId);
  const [renaming, setRenaming] = useState<string | null>(null);
  const over = useDrag((s) => (s.over?.target === "source" ? s.over : null));
  const menu = useSourceMenu();
  const list = useRef(p.sources);
  list.current = p.sources;
  useEffect(
    () =>
      dropTarget("source", {
        accepts: (l, id) => l.kind === "source" && l.id !== id,
        between: () => true,
        drop: (l, id, half) => {
          if (l.kind !== "source") return;
          const ids = list.current.map((s) => s.id).filter((i) => i !== l.id);
          ids.splice(ids.indexOf(id) + (half === "before" ? 0 : 1), 0, l.id);
          void run({ op: "orderSources", ids }, "Order changed.");
        },
      }),
    [],
  );
  useEffect(() => {
    document.querySelector(`[data-drop=source][data-id="${at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const open = (id: string) => set({ sourceId: id, selected: null, current: null, picking: null });
  const row = (s: SourceCard) => {
    const half = over?.id === s.id ? over.half : null;
    return (
      <ContextMenu
        key={s.id}
        items={() => menu(s, () => setRenaming(s.id))}
        role="option"
        aria-selected={s.id === at}
        tabIndex={s.id === at || (!at && s === p.sources[0]) ? 0 : -1}
        data-drop="source"
        data-id={s.id}
        className={cx(
          "row relative gap-2 px-2 -outline-offset-2",
          half === "before" &&
            "before:absolute before:inset-x-0 before:-top-px before:h-[2px] before:bg-thread",
          half &&
            half !== "before" &&
            "after:absolute after:inset-x-0 after:-bottom-px after:h-[2px] after:bg-thread",
        )}
        onPointerDown={(e) => renaming !== s.id && carry(e, { kind: "source", id: s.id, label: s.name })}
        onClick={() => open(s.id)}
        onDoubleClick={() => setRenaming(s.id)}
        onKeyDown={(e) => {
          if (renaming) return;
          const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
          const next = d && p.sources[p.sources.indexOf(s) + d];
          if (next) {
            e.preventDefault();
            open(next.id);
            requestAnimationFrame(() =>
              document.querySelector<HTMLElement>(`[data-drop=source][data-id="${next.id}"]`)?.focus(),
            );
          }
          if (e.key === "F2") setRenaming(s.id);
          if (isDelete(e)) removeSource(s);
        }}
      >
        <SourceIcon kind={s.kind} />
        {renaming === s.id ? (
          <Draft
            value={s.name}
            autoFocus
            aria-label="Name of the source"
            className="h-6"
            onSave={(name) => void editSource(s.id, { name })}
            onBlurCapture={() => setTimeout(() => setRenaming(null), 0)}
          />
        ) : (
          <span className="min-w-0 flex-1 truncate">{s.name}</span>
        )}
        {s.missing && (
          <span title="The file is missing">
            <WarningCircle size={14} className="shrink-0 text-fault" />
          </span>
        )}
        <span className="shrink-0 text-12 text-ink-3">{s.codings || ""}</span>
      </ContextMenu>
    );
  };
  const groups = p.sets.filter((g) => g.kind === "group" && g.members.some((m) => m.kind === "source"));
  const grouped = new Set(groups.flatMap((g) => g.members.map((m) => m.id)));
  // A source in several groups stands in the first.
  const seen = new Set<string>();
  const loose = p.sources.filter((s) => !grouped.has(s.id));
  return (
    <section aria-label="Sources" className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center py-1 pr-2 pl-3">
        <h2 className="flex-1">Sources</h2>
        <DropMenu
          align="end"
          trigger={
            <IconButton label="Add sources" keys="Ctrl+O">
              <Plus size={15} />
            </IconButton>
          }
          items={[
            { label: "Add files…", keys: "Ctrl+O", run: () => void addSources() },
            { label: "Type or paste a text…", run: () => show({ type: "newText" }) },
          ]}
        />
      </div>
      <div role="listbox" aria-label="Sources" className="min-h-0 flex-1 overflow-auto px-1 pb-2">
        {!p.sources.length && (
          <p className="px-2 py-1 text-pretty text-ink-2">
            Add interviews, notes, PDFs, pictures or recordings.
          </p>
        )}
        {groups.map((g) => {
          const mine = p.sources.filter((s) => g.members.some((m) => m.id === s.id) && !seen.has(s.id));
          for (const s of mine) seen.add(s.id);
          return (
            <div key={g.id} role="group" aria-label={g.name} className="mb-1">
              <ContextMenu
                items={() => [
                  { label: "Rename", run: () => setRenaming(g.id) },
                  {
                    label: "Remove the group, keep its sources",
                    run: () => void run({ op: "deleteSets", ids: [g.id] }, `Group “${g.name}” removed.`),
                  },
                ]}
              >
                {renaming === g.id ? (
                  <Draft
                    value={g.name}
                    autoFocus
                    aria-label="Name of the group"
                    className="h-6 text-12"
                    onSave={(name) => void editSet(g.id, { name })}
                    onBlurCapture={() => setTimeout(() => setRenaming(null), 0)}
                  />
                ) : (
                  // biome-ignore lint/a11y/noStaticElementInteractions: a second way to Rename in the menu
                  <div
                    className="truncate px-2 pt-1 pb-0.5 text-12 text-ink-2"
                    onDoubleClick={() => setRenaming(g.id)}
                  >
                    {g.name}
                  </div>
                )}
              </ContextMenu>
              {mine.map(row)}
            </div>
          );
        })}
        {groups.length > 0 && loose.length > 0 && (
          <div className="px-2 pt-1 text-12 text-ink-2">Not in a group</div>
        )}
        {loose.map(row)}
      </div>
    </section>
  );
}
