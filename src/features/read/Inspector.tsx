// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ArrowsOutLineHorizontal, NotePencil, Star, Trash } from "@phosphor-icons/react";
import { Button, cx, Draft, DropMenu, IconButton, Thread } from "@/components/ui";
import { editSource, run, useProject } from "@/lib/actions";
import { Units } from "@/lib/anchor";
import { clock, plural, when } from "@/lib/format";
import type { Memo, Place, SourceView, Target } from "@/lib/ipc";
import { go, set, useUi } from "@/lib/store";
import { Values } from "../cases/Values";
import { FindingLinks } from "../findings/Weigh";
import type { Passage } from "./passages";

export async function newMemo(links: Target[], place?: Place, title = "Untitled memo") {
  const memo: Memo = { id: "", title, body: "", created: "", modified: "", createdBy: null, links };
  const c = await run({ op: "saveMemo", memo, place });
  if (c?.id) go("memos", { memoId: c.id });
}

export function MemoLinks({ kind, id }: Target) {
  const p = useProject();
  const list = p.memos.filter((m) => m.links.some((l) => l.kind === kind && l.id === id));
  return (
    <section>
      <div className="flex items-center">
        <h2 className="flex-1">Memos</h2>
        <IconButton label="Write a memo" onClick={() => void newMemo([{ kind, id } as Target])}>
          <NotePencil size={15} />
        </IconButton>
      </div>
      {list.map((m) => (
        <button
          key={m.id}
          type="button"
          className="row w-full px-1.5 text-left font-serif text-14"
          onClick={() => go("memos", { memoId: m.id })}
        >
          <span className="truncate">{m.title}</span>
        </button>
      ))}
    </section>
  );
}

export function Inspector({ data, passages }: { data: SourceView; passages: Passage[] }) {
  const p = useProject();
  const { selected, current } = useUi();
  const passage = passages.find((x) => x.sel.id === selected);
  const s = data.source;
  if (!passage) {
    const links = p.caseLinks.filter((l) => l.sourceId === s.id && !l.selectionId);
    const words = p.sources.find((x) => x.id === s.id)?.words ?? 0;
    return (
      <div className="flex flex-col gap-4 p-3">
        <div>
          <Draft
            area
            rows={1}
            value={s.name}
            aria-label="Name of the source"
            className="bare -mx-2 !w-[calc(100%+16px)] field-sizing-content resize-none !text-17 leading-[1.3]"
            onSave={(name) => void editSource(s.id, { name })}
          />
          <p className="text-12 text-ink-2">
            {[
              words ? plural(words, "word") : "",
              s.pages ? plural(s.pages, "page") : "",
              s.durationMs ? clock(s.durationMs) : "",
              s.width && s.kind === "image" ? `${s.width} × ${s.height} px` : "",
              `added ${when(s.created)}`,
            ]
              .filter(Boolean)
              .join(", ")}
          </p>
          {s.originalName && <p className="truncate text-12 text-ink-3">{s.originalName}</p>}
        </div>
        <Draft
          area
          rows={3}
          value={s.description}
          aria-label="Notes about this source"
          placeholder="Notes about this source"
          onSave={(description) => void editSource(s.id, { description })}
        />
        <section>
          <div className="flex items-center">
            <h2 className="flex-1">Cases</h2>
            <DropMenu
              align="end"
              trigger={<Button look="plain">Link…</Button>}
              items={[
                ...p.cases.map((c) => {
                  const link = links.find((l) => l.caseId === c.id);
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
                null,
                {
                  label: "New case for this source",
                  run: async () => {
                    const c = await run({
                      op: "saveCase",
                      case: { id: "", name: s.name, description: "", sort: p.cases.length },
                    });
                    if (c?.id)
                      await run(
                        { op: "linkCase", caseId: c.id, sourceId: s.id, place: null },
                        `Case “${s.name}” added.`,
                      );
                  },
                },
              ]}
            />
          </div>
          {links.map((l) => {
            const c = p.cases.find((x) => x.id === l.caseId);
            return c ? (
              <div key={l.id} className="mb-2">
                <button
                  type="button"
                  className="font-semibold hover:underline"
                  onClick={() => go("cases", { caseId: c.id })}
                >
                  {c.name}
                </button>
                <Values target={{ kind: "case", id: c.id }} />
              </div>
            ) : null;
          })}
          {!links.length && (
            <p className="text-12 text-ink-3">A case is a person or group this source is about.</p>
          )}
        </section>
        <MemoLinks kind="source" id={s.id} />
      </div>
    );
  }
  const { sel, codes } = passage;
  const quote =
    sel.start !== null && sel.end !== null
      ? new Units(data.text ?? "").slice(sel.start, sel.end)
      : sel.t1 !== null
        ? `${clock(sel.t1)} to ${clock(sel.t2 ?? 0)}`
        : sel.x1 !== null
          ? "Area in the picture"
          : "Whole source";
  const linked = p.caseLinks.filter((l) => l.selectionId === sel.id);
  const canResize =
    current &&
    ((current.start != null && sel.start !== null) ||
      (current.x1 != null && sel.x1 !== null) ||
      (current.t1 != null && sel.t1 !== null));
  return (
    <div className="flex flex-col gap-4 p-3">
      <blockquote className="selectable max-h-[180px] overflow-auto font-serif text-14 leading-[1.5] whitespace-pre-wrap">
        {quote}
      </blockquote>
      {canResize && (
        <Button
          onClick={() =>
            void run(
              { op: "resizeSelection", place: { ...sel, ...current, id: sel.id } },
              "Passage changed.",
            ).then((c) => {
              // Two passages with the same borders become one.
              if (c?.id) set({ selected: c.id, current: null });
            })
          }
        >
          <ArrowsOutLineHorizontal size={14} /> Change to what is marked
        </Button>
      )}
      <section>
        <h2 className="mb-1">Codes</h2>
        {codes.map((c) => (
          <div key={c.id} className="row group gap-2 pl-1.5">
            <Thread colour={c.code.colour} />
            <button
              type="button"
              className="min-w-0 flex-1 truncate text-left hover:underline"
              title="Open in codebook"
              onClick={() => go("codebook", { codeId: c.code.id })}
            >
              {c.code.name}
            </button>
            {p.users.length > 1 && (
              <span className="text-11 text-ink-3" title={p.users.find((u) => u.id === c.userId)?.name}>
                {p.users.find((u) => u.id === c.userId)?.initials}
              </span>
            )}
            <IconButton
              label={c.example ? "No longer an example" : "Mark as a typical example"}
              aria-pressed={c.example}
              className="size-6"
              onClick={() => void run({ op: "setExample", codingId: c.id, on: !c.example })}
            >
              <Star size={14} weight={c.example ? "fill" : "regular"} />
            </IconButton>
            <IconButton
              label={`Remove ${c.code.name}`}
              className="size-6"
              onClick={() =>
                void run({ op: "removeCodings", ids: [c.id] }, `“${c.code.name}” removed from the passage.`)
              }
            >
              <Trash size={14} />
            </IconButton>
          </div>
        ))}
        <Button
          className="mt-1.5"
          onClick={(e) => {
            const r = e.currentTarget.getBoundingClientRect();
            set({ picking: { place: sel, at: { x: r.left - 60, y: r.bottom }, typed: "" } });
          }}
        >
          Add a code…
        </Button>
      </section>
      <Draft
        key={sel.id}
        area
        rows={3}
        value={sel.comment}
        aria-label="Comment on this passage"
        placeholder="Comment on this passage"
        onSave={(comment) => void run({ op: "setComment", selectionId: sel.id, comment })}
      />
      <section>
        <div className="flex items-center">
          <h2 className="flex-1">Cases</h2>
          <DropMenu
            align="end"
            trigger={
              <Button look="plain" disabled={!p.cases.length}>
                Link…
              </Button>
            }
            items={p.cases.map((c) => {
              const l = linked.find((x) => x.caseId === c.id);
              return {
                label: c.name,
                checked: !!l,
                run: () =>
                  void run(
                    l
                      ? { op: "unlinkCase", ids: [l.id] }
                      : { op: "linkCase", caseId: c.id, sourceId: s.id, place: sel },
                  ),
              };
            })}
          />
        </div>
        <p className={cx("text-12", linked.length ? "" : "text-ink-3")}>
          {linked.map((l) => p.cases.find((c) => c.id === l.caseId)?.name).join(", ") ||
            "Follows the cases of the source."}
        </p>
      </section>
      <FindingLinks place={sel} />
      <MemoLinks kind="selection" id={sel.id} />
      <p className="text-12 text-ink-3">
        {[p.users.find((u) => u.id === sel.createdBy)?.name, when(sel.created)].filter(Boolean).join(", ")}
      </p>
    </div>
  );
}
