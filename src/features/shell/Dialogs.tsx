// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Check, Dialog, Fault, Field, Spinner, Thread } from "@/components/ui";
import { client, fail, opened, refresh, run, useProject, work } from "@/lib/actions";
import { flat, tree, under } from "@/lib/codes";
import { plural, when } from "@/lib/format";
import { type Attribute, type AttributeType, api, asError, type Swap } from "@/lib/ipc";
import { dismiss, say, set, show, useUi } from "@/lib/store";
import { Pack, Reason } from "../findings/dialogs";
import { Settings } from "../settings/Settings";
import { Palette } from "./Palette";
import { Shortcuts } from "./Shortcuts";

export function Dialogs({ open }: { open: boolean }) {
  const d = useUi((s) => s.dialog);
  if (!d) return null;
  if (d.type === "shortcuts") return <Shortcuts />;
  if (d.type === "settings") return <Settings page={d.page} open={open} />;
  if (d.type === "newProject") return <NewProject />;
  if (d.type === "report") return <Told {...d} />;
  if (d.type === "confirm")
    return (
      <Dialog
        title={d.title}
        width={420}
        footer={
          <>
            <Button data-first onClick={dismiss}>
              Cancel
            </Button>
            <Button
              look={d.danger ? "fault" : "main"}
              onClick={() => {
                dismiss();
                d.run();
              }}
            >
              {d.yes}
            </Button>
          </>
        }
      >
        <p className="text-pretty">{d.text}</p>
      </Dialog>
    );
  if (!open) return null;
  if (d.type === "palette") return <Palette />;
  if (d.type === "newText") return <NewText />;
  if (d.type === "names") return <Names />;
  if (d.type === "speakers") return <Speakers sourceId={d.sourceId} />;
  if (d.type === "merge") return <Merge ids={d.ids} />;
  if (d.type === "split") return <Split id={d.id} />;
  if (d.type === "reason") return <Reason />;
  if (d.type === "pack") return <Pack />;
  if (d.type === "backups") return <Backups />;
  if (d.type === "colleague") return <Colleague />;
  if (d.type === "attribute") return <AttributeForm id={d.id} />;
  return null;
}

const Told = ({ title, lines, problems }: { title: string; lines: string[]; problems?: string[] }) => (
  <Dialog
    title={title}
    width={520}
    footer={
      <Button look="main" data-first onClick={dismiss}>
        Done
      </Button>
    }
  >
    <div className="selectable flex flex-col gap-2">
      {lines.map((l) => (
        <p key={l}>{l}</p>
      ))}
      {!!problems?.length && (
        <>
          <h3 className="mt-2">Please check</h3>
          <ul className="flex list-disc flex-col gap-1.5 pl-4">
            {problems.map((l) => (
              <li key={l} className="break-words">
                {l}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  </Dialog>
);

function NewProject() {
  const coder = client.getQueryData<{ settings: { coder: string } }>(["info"])?.settings.coder ?? "";
  const [name, setName] = useState("");
  const [about, setAbout] = useState("");
  const [me, setMe] = useState(coder);
  const [error, setError] = useState<unknown>(null);
  const save = async () => {
    try {
      const id = await api.createProject(name, about, me);
      dismiss();
      await opened(id);
    } catch (e) {
      setError(e);
    }
  };
  return (
    <Dialog
      title="New project"
      width={460}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button look="main" disabled={!name.trim()} onClick={save}>
            Create project
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (name.trim()) void save();
        }}
      >
        {error !== null && <Fault error={asError(error)} />}
        <Field label="Name">
          {(id) => (
            <input
              id={id}
              data-first
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          )}
        </Field>
        <Field label="Research question or notes">
          {(id) => (
            <textarea
              id={id}
              rows={3}
              className="input"
              value={about}
              onChange={(e) => setAbout(e.target.value)}
            />
          )}
        </Field>
        <Field label="Your name" hint="Your coding is saved under this name, so two coders can be compared.">
          {(id) => <input id={id} className="input" value={me} onChange={(e) => setMe(e.target.value)} />}
        </Field>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}

function NewText() {
  const [name, setName] = useState("");
  const [text, setText] = useState("");
  const [error, setError] = useState<unknown>(null);
  const save = async () => {
    try {
      const id = await api.addText(name.trim() || "Untitled text", text);
      dismiss();
      await refresh();
      set({ view: "read", sourceId: id, selected: null });
      say("Text added.", { undo: true });
    } catch (e) {
      setError(e);
    }
  };
  return (
    <Dialog
      title="Type or paste a text"
      width={680}
      height={520}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button look="main" disabled={!text.trim()} onClick={save}>
            Add text
          </Button>
        </>
      }
    >
      <div className="flex h-full flex-col gap-3">
        {error !== null && <Fault error={asError(error)} />}
        <Field label="Name">
          {(id) => (
            <input
              id={id}
              data-first
              className="input"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          )}
        </Field>
        <Field label="Text" className="min-h-0 flex-1">
          {(id) => (
            <textarea
              id={id}
              className="input min-h-0 flex-1 resize-none"
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
          )}
        </Field>
      </div>
    </Dialog>
  );
}

function Names() {
  const p = useProject();
  const at = useUi((s) => s.sourceId);
  const texts = p.sources.filter((s) => s.rev !== null);
  const [rows, setRows] = useState<Swap[]>([{ find: "", replace: "" }]);
  const [whole, setWhole] = useState(true);
  const [exact, setExact] = useState(true);
  const [all, setAll] = useState(true);
  const swaps = rows.filter((r) => r.find.trim());
  const ids = all ? texts.map((t) => t.id) : texts.filter((t) => t.id === at).map((t) => t.id);
  const seen = useQuery({
    queryKey: ["p", "names", swaps, ids, whole, exact],
    queryFn: () => api.previewNames(swaps, ids, whole, exact),
    enabled: swaps.length > 0,
    placeholderData: (d) => d,
  });
  const total = swaps.length ? (seen.data?.total ?? 0) : 0;
  const edit = (i: number, r: Partial<Swap>) => setRows(rows.map((x, k) => (k === i ? { ...x, ...r } : x)));
  return (
    <Dialog
      title="Replace names"
      width={640}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button
            look="main"
            disabled={!total}
            onClick={async () => {
              dismiss();
              await run(
                { op: "replaceNames", swaps, sourceIds: ids, wholeWord: whole, matchCase: exact },
                `${plural(total, "place")} replaced. All codes stayed on their passages.`,
              );
            }}
          >
            Replace {total ? plural(total, "place") : ""}
          </Button>
        </>
      }
    >
      <p className="mb-3 text-pretty text-ink-2">
        Protect the people in your study. Codes move with the text. Original PDF, sound and picture files are
        not changed. Only the words you type are replaced, so look for places and jobs that give somebody
        away.
      </p>
      <div className="flex flex-col gap-1.5">
        {rows.map((r, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: rows are only added at the end
          <div key={i} className="flex items-center gap-2">
            <input
              className="input"
              aria-label={`Name ${i + 1}`}
              placeholder="Name in the text"
              data-first={i === 0 ? "" : undefined}
              value={r.find}
              onChange={(e) => edit(i, { find: e.target.value })}
            />
            <input
              className="input"
              aria-label={`Replacement ${i + 1}`}
              placeholder="Replacement, such as P1"
              value={r.replace}
              onChange={(e) => edit(i, { replace: e.target.value })}
            />
          </div>
        ))}
        <Button
          look="plain"
          className="self-start"
          onClick={() => setRows([...rows, { find: "", replace: "" }])}
        >
          Another name
        </Button>
      </div>
      <div className="mt-3 flex flex-wrap gap-x-5 gap-y-2">
        <Check label="Whole words only" checked={whole} onChange={(e) => setWhole(e.target.checked)} />
        <Check label="Match capital letters" checked={exact} onChange={(e) => setExact(e.target.checked)} />
        <Check label="In all texts" checked={all} onChange={(e) => setAll(e.target.checked)} />
      </div>
      <div className="mt-3 h-[180px] overflow-auto rounded-[3px] border bg-raised p-2 font-serif text-14">
        {!swaps.length && (
          <p className="font-sans text-13 text-ink-3">Type a name to see every place where it occurs.</p>
        )}
        {swaps.length > 0 && !total && !seen.isFetching && (
          <p className="font-sans text-13">Not found in the texts.</p>
        )}
        {swaps.length > 0 &&
          seen.data?.hits.slice(0, 100).map((h) => (
            <p key={`${h.sourceId}${h.start}`} className="truncate">
              …{h.left.slice(-40)}
              <mark className="bg-select text-ink">{h.hit}</mark>
              {h.right.slice(0, 50)}…
            </p>
          ))}
      </div>
    </Dialog>
  );
}

function Speakers({ sourceId }: { sourceId: string }) {
  const p = useProject();
  const list = useQuery({ queryKey: ["p", "speakers", sourceId], queryFn: () => api.speakers(sourceId) });
  const [pick, setPick] = useState<Record<string, string>>({});
  const value = (name: string) =>
    pick[name] ??
    p.cases.find((c) => c.name.toLowerCase() === name.toLowerCase())?.id ??
    (/interview|moderator/i.test(name) ? "" : "new");
  const chosen = (list.data ?? []).filter((s) => value(s.name));
  return (
    <Dialog
      title="Link speakers to cases"
      width={520}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button
            look="main"
            disabled={!chosen.length}
            onClick={async () => {
              dismiss();
              await run(
                {
                  op: "assignSpeakers",
                  sourceId,
                  speakers: chosen.map((s) => ({
                    name: s.name,
                    caseId: value(s.name) === "new" ? null : value(s.name),
                  })),
                },
                (c) => `${plural(c.count, "turn")} linked to cases.`,
              );
            }}
          >
            Link turns
          </Button>
        </>
      }
    >
      <p className="mb-3 text-pretty text-ink-2">
        Lines that start with a name and a colon are turns of that person. Linked turns can be filtered by the
        attributes of the case.
      </p>
      {list.data?.length === 0 && <p>No speakers were found. Lines need to start like this: “Marta: …”.</p>}
      {list.data?.map((s) => (
        <div key={s.name} className="flex items-center gap-3 border-b py-1.5">
          <span className="min-w-0 flex-1 truncate font-semibold">{s.name}</span>
          <span className="text-12 text-ink-3">{plural(s.turns, "turn")}</span>
          <select
            className="input w-[200px]"
            aria-label={`Case for ${s.name}`}
            value={value(s.name)}
            onChange={(e) => setPick({ ...pick, [s.name]: e.target.value })}
          >
            <option value="">Do not link</option>
            <option value="new">New case “{s.name}”</option>
            {p.cases.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
      ))}
    </Dialog>
  );
}

function Merge({ ids }: { ids: string[] }) {
  const p = useProject();
  const [into, setInto] = useState(ids.length > 1 ? (ids[0] as string) : "");
  const taken = new Set(ids.length > 1 ? [] : ids.flatMap((i) => [...under(p.codes, i)]));
  const list =
    ids.length > 1 ? p.codes.filter((c) => ids.includes(c.id)) : flat(tree(p.codes)).map((n) => n.code);
  const from = ids.filter((i) => i !== into);
  const name = (i: string) => p.codes.find((c) => c.id === i)?.name;
  return (
    <Dialog
      title={ids.length > 1 ? "Merge codes" : `Merge “${name(ids[0] as string)}” into another code`}
      width={460}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button
            look="main"
            disabled={!into || !from.length}
            onClick={async () => {
              dismiss();
              await run({ op: "mergeCodes", from, into }, `Merged into “${name(into)}”.`);
              set({ codeId: into });
            }}
          >
            Merge
          </Button>
        </>
      }
    >
      <p className="mb-2 text-pretty text-ink-2">
        Quotes, memos and codes inside move to the code you keep. The other definitions are added below its
        own.
      </p>
      <div
        role="radiogroup"
        aria-label="Keep this code"
        className="flex max-h-[300px] flex-col overflow-auto"
      >
        {list.map((c) => (
          <label key={c.id} className="row gap-2 px-2">
            <input
              type="radio"
              name="into"
              className="accent-[var(--thread)]"
              disabled={taken.has(c.id)}
              checked={into === c.id}
              onChange={() => setInto(c.id)}
            />
            <Thread colour={c.colour} hollow={!c.codable} />
            <span className={taken.has(c.id) ? "truncate text-ink-3" : "truncate"}>{c.name}</span>
            <span className="ml-auto text-12 text-ink-3">{p.counts[c.id] ?? 0}</span>
          </label>
        ))}
      </div>
    </Dialog>
  );
}

function Split({ id }: { id: string }) {
  const p = useProject();
  const code = p.codes.find((c) => c.id === id);
  const quotes = useQuery({
    queryKey: ["p", "split", id],
    queryFn: () =>
      api.retrieve({
        any: [id],
        all: [],
        none: [],
        near: [],
        nearBy: "line",
        nearWords: 0,
        subcodes: false,
        shared: false,
        text: "",
        examples: false,
        filter: { sources: [], groups: [], cases: [], users: [], attributes: [] },
      }),
  });
  const [name, setName] = useState("");
  const [on, setOn] = useState<ReadonlySet<string>>(new Set());
  const [keep, setKeep] = useState(false);
  const [below, setBelow] = useState(true);
  const codings = (quotes.data ?? [])
    .filter((q) => on.has(q.selectionId))
    .flatMap((q) => q.codes.filter((c) => c.codeId === id).map((c) => c.codingId));
  return (
    <Dialog
      title={`Split “${code?.name}”`}
      width={680}
      footer={
        <>
          <span className="mr-auto text-12 text-ink-2">{plural(on.size, "quote")} chosen</span>
          <Button onClick={dismiss}>Cancel</Button>
          <Button
            look="main"
            disabled={!name.trim() || !on.size}
            onClick={async () => {
              dismiss();
              const c = await run(
                { op: "splitCode", id, name, codingIds: codings, keep, under: below },
                `“${name.trim()}” now has ${plural(on.size, "quote")}.`,
              );
              if (c?.id) set({ codeId: c.id });
            }}
          >
            Split
          </Button>
        </>
      }
    >
      <Field label="Name of the new code">
        {(i) => (
          <input id={i} data-first className="input" value={name} onChange={(e) => setName(e.target.value)} />
        )}
      </Field>
      <div className="my-3 flex flex-wrap gap-x-6 gap-y-2">
        <Check
          label={`Place it inside “${code?.name}”`}
          checked={below}
          onChange={(e) => setBelow(e.target.checked)}
        />
        <Check
          label="Keep the old code on these quotes too"
          checked={keep}
          onChange={(e) => setKeep(e.target.checked)}
        />
      </div>
      <div className="flex max-h-[320px] flex-col overflow-auto rounded-[3px] border bg-raised">
        {quotes.data?.length === 0 && <p className="p-3 text-ink-2">This code has no quotes yet.</p>}
        {quotes.data?.map((q) => (
          <label key={q.selectionId} className="flex gap-2 border-b px-3 py-2 last:border-0 hover:bg-hover">
            <input
              type="checkbox"
              className="mt-1 size-[14px] shrink-0 accent-[var(--thread)]"
              checked={on.has(q.selectionId)}
              onChange={(e) => {
                const next = new Set(on);
                if (e.target.checked) next.add(q.selectionId);
                else next.delete(q.selectionId);
                setOn(next);
              }}
            />
            <span className="min-w-0">
              <span className="line-clamp-3 font-serif text-14">{q.text || "Area or time in a file"}</span>
              <span className="text-12 text-ink-3">
                {p.sources.find((s) => s.id === q.place.sourceId)?.name}
              </span>
            </span>
          </label>
        ))}
      </div>
    </Dialog>
  );
}

function Backups() {
  const list = useQuery({ queryKey: ["p", "backups"], queryFn: api.backups });
  return (
    <Dialog title="Backups" width={520}>
      <div className="mb-3 flex items-start gap-3">
        <p className="flex-1 text-pretty text-ink-2">
          Themeloom copies a project the first time you open it each day, and keeps the last twelve copies.
          Going back replaces the project with that copy, and the present state is copied first.
        </p>
        <Button
          onClick={() =>
            void api.makeBackup().then(() => {
              void list.refetch();
            }, fail)
          }
        >
          Back up now
        </Button>
      </div>
      {list.isPending && <Spinner />}
      {list.data?.length === 0 && <p>No backups yet. The first is made when you next open this project.</p>}
      {list.data?.map((b) => (
        <div key={b.id} className="flex items-center gap-3 border-b py-1.5">
          <span className="font-semibold">{when(b.when)}</span>
          <span className="text-ink-2">
            {plural(b.sources, "source")}, {plural(b.codings, "coding")}
          </span>
          <Button
            className="ml-auto"
            onClick={() =>
              show({
                type: "confirm",
                title: "Go back to this backup?",
                text: `The project returns to its state of ${when(b.when)}. What you have now is saved as a new backup.`,
                yes: "Go back",
                run: async () => {
                  try {
                    await api.restoreBackup(b.id);
                    await refresh();
                    say("The backup is in use now.");
                  } catch (e) {
                    fail(e);
                  }
                },
              })
            }
          >
            Go back to this
          </Button>
        </div>
      ))}
    </Dialog>
  );
}

function Colleague() {
  return (
    <Dialog title="Add a colleague's coding" width={500}>
      <ol className="mb-4 flex list-decimal flex-col gap-2 pl-5 text-pretty">
        <li>Export this project as a .qdpx file and send it to your colleague.</li>
        <li>They import it in Themeloom, code under their own name, and export it again.</li>
        <li>Choose their file here. Their codings, codes and memos are added to yours.</li>
      </ol>
      <p className="mb-4 text-pretty text-ink-2">
        The texts must be the same in both copies. To start this project from their file instead, go to All
        projects and import it there.
      </p>
      <Button
        look="main"
        data-first
        onClick={async () => {
          const [path] = await api.pickFiles("qdpx").catch((e) => (fail(e), []));
          if (!path) return;
          const r = await work("Reading the colleague's project", () => api.mergeProject(path));
          if (!r) return;
          await refresh();
          show({
            type: "report",
            title: "Coding added",
            lines: [`${plural(r.added, "coding")} added. Compare the two of you under Analysis, Agreement.`],
            problems: r.notes,
          });
        }}
      >
        Choose their file…
      </Button>
    </Dialog>
  );
}

const TYPES: [AttributeType, string][] = [
  ["Text", "Text"],
  ["Integer", "Whole number"],
  ["Float", "Number"],
  ["Boolean", "Yes or no"],
  ["Date", "Date"],
  ["DateTime", "Date and time"],
];
function AttributeForm({ id }: { id: string | null }) {
  const p = useProject();
  const old = p.attributes.find((a) => a.id === id);
  const [a, setA] = useState<Attribute>(
    old ?? { id: "", name: "", type: "Text", description: "", sort: p.attributes.length },
  );
  const used = old ? p.values.filter((v) => v.attributeId === old.id).length : 0;
  const save = () => {
    dismiss();
    void run({ op: "saveAttribute", attribute: a });
  };
  return (
    <Dialog
      title={old ? "Change attribute" : "New attribute"}
      width={420}
      footer={
        <>
          {old && (
            <Button
              look="fault"
              className="mr-auto"
              onClick={() => {
                dismiss();
                void run({ op: "deleteAttribute", id: old.id }, `Attribute “${old.name}” removed.`);
              }}
            >
              Remove
            </Button>
          )}
          <Button onClick={dismiss}>Cancel</Button>
          <Button look="main" disabled={!a.name.trim()} onClick={save}>
            Save
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(e) => {
          e.preventDefault();
          if (a.name.trim()) save();
        }}
      >
        <Field label="Name">
          {(i) => (
            <input
              id={i}
              data-first
              className="input"
              placeholder="Age, role, organisation"
              value={a.name}
              onChange={(e) => setA({ ...a, name: e.target.value })}
            />
          )}
        </Field>
        <Field
          label="Type"
          hint={
            used > 0 && a.type !== old?.type ? "Values that do not fit the new type are refused." : undefined
          }
        >
          {(i) => (
            <select
              id={i}
              className="input"
              value={a.type}
              onChange={(e) => setA({ ...a, type: e.target.value as AttributeType })}
            >
              {TYPES.map(([v, l]) => (
                <option key={v} value={v}>
                  {l}
                </option>
              ))}
            </select>
          )}
        </Field>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}
