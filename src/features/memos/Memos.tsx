// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus, Trash, X } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, cx, Draft, DropMenu, Empty, IconButton, type Item, Thread } from "@/components/ui";
import { editMemo, run, saveReport, useProject } from "@/lib/actions";
import { plural, short, when } from "@/lib/format";
import { api, type Memo, type Target } from "@/lib/ipc";
import { keysFor } from "@/lib/platform";
import { emptyQuery, go, jump, set, useUi } from "@/lib/store";
import { placeName, quoteText } from "../quotes/QuoteRow";
import { newMemo } from "../read/Inspector";

function Links({ memo }: { memo: Memo }) {
  const p = useProject();
  const save = (links: Target[]) => void editMemo(memo.id, { links });
  const ids = memo.links.filter((l) => l.kind === "selection").map((l) => l.id);
  const quotes = useQuery({
    queryKey: ["p", "quotesOf", ids],
    queryFn: () => api.quotesOf(ids),
    enabled: ids.length > 0,
    placeholderData: (d) => d,
  });
  const toggle = (t: Target): Item => {
    const on = memo.links.some((l) => l.kind === t.kind && l.id === t.id);
    const name =
      t.kind === "code"
        ? p.codes.find((c) => c.id === t.id)?.name
        : t.kind === "source"
          ? p.sources.find((c) => c.id === t.id)?.name
          : t.kind === "case"
            ? p.cases.find((c) => c.id === t.id)?.name
            : p.sets.find((c) => c.id === t.id)?.name;
    return {
      label: name ?? "",
      checked: on,
      run: () => save(on ? memo.links.filter((l) => l.id !== t.id) : [...memo.links, t]),
    };
  };
  const of = (kind: Target["kind"], list: { id: string }[]) => list.map((x) => toggle({ kind, id: x.id }));
  const show = (l: Target): { name: string; colour?: string; open: () => void } | null => {
    if (l.kind === "code") {
      const c = p.codes.find((x) => x.id === l.id);
      return c ? { name: c.name, colour: c.colour, open: () => go("codebook", { codeId: c.id }) } : null;
    }
    if (l.kind === "source") {
      const s = p.sources.find((x) => x.id === l.id);
      return s ? { name: s.name, open: () => jump(s.id) } : null;
    }
    if (l.kind === "case") {
      const c = p.cases.find((x) => x.id === l.id);
      return c ? { name: c.name, open: () => go("cases", { caseId: c.id }) } : null;
    }
    if (l.kind === "set") {
      const s = p.sets.find((x) => x.id === l.id);
      return s ? { name: s.name, open: () => go(s.kind === "theme" ? "themes" : "read") } : null;
    }
    if (l.kind === "project")
      return { name: "The whole project", open: () => go("quotes", { query: emptyQuery }) };
    return null;
  };
  return (
    <section aria-label="Linked to" className="mt-6 border-t pt-3">
      <div className="mb-1 flex items-center">
        <h2 className="flex-1">Linked to</h2>
        <DropMenu
          align="end"
          trigger={<Button look="plain">Link…</Button>}
          items={[
            { label: "Codes", items: of("code", p.codes), disabled: !p.codes.length },
            { label: "Sources", items: of("source", p.sources), disabled: !p.sources.length },
            { label: "Cases", items: of("case", p.cases), disabled: !p.cases.length },
            {
              label: "Themes",
              items: of(
                "set",
                p.sets.filter((s) => s.kind === "theme"),
              ),
              disabled: !p.sets.some((s) => s.kind === "theme"),
            },
          ]}
        />
      </div>
      {!memo.links.length && (
        <p className="text-ink-2">
          Nothing yet. A memo about a passage is made in the text with {keysFor("Ctrl+M")}.
        </p>
      )}
      {memo.links.map((l) => {
        const q = l.kind === "selection" ? quotes.data?.find((x) => x.selectionId === l.id) : undefined;
        const s = show(l);
        if (!q && !s) return null;
        return (
          <div key={l.kind + l.id} className="row group gap-2 px-1.5">
            <button
              type="button"
              className="flex min-w-0 flex-1 items-center gap-2 py-1 text-left"
              onClick={() => (q ? jump(q.place.sourceId, { id: l.id }) : s?.open())}
            >
              {s?.colour && <Thread colour={s.colour} />}
              {q ? (
                <span className="min-w-0">
                  <span className="line-clamp-2 font-serif text-14">“{short(quoteText(q), 220)}”</span>
                  <span className="text-12 text-ink-2">
                    {placeName(q, p.sources.find((x) => x.id === q.place.sourceId)?.name)}
                  </span>
                </span>
              ) : (
                <span className="truncate">{s?.name}</span>
              )}
            </button>
            <IconButton
              label="Remove this link"
              className="size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
              onClick={() => save(memo.links.filter((x) => x.id !== l.id))}
            >
              <X size={12} />
            </IconButton>
          </div>
        );
      })}
    </section>
  );
}

export default function Memos() {
  const p = useProject();
  const memoId = useUi((s) => s.memoId);
  const [text, setText] = useState("");
  const want = text.trim().toLowerCase();
  const list = p.memos
    .filter((m) => !want || m.title.toLowerCase().includes(want) || m.body.toLowerCase().includes(want))
    .sort((a, b) => b.modified.localeCompare(a.modified));
  const memo = p.memos.find((m) => m.id === memoId) ?? list[0];
  // Typing in the title and in the text saves on its own, so each keeps the other's latest state.
  const save = (m: Partial<Memo>) => memo && void editMemo(memo.id, m);
  return (
    <>
      <aside aria-label="All memos" className="flex w-[280px] shrink-0 flex-col border-r bg-panel">
        <div className="flex shrink-0 items-center gap-1 p-2">
          <input
            className="input"
            aria-label="Find in memos"
            placeholder="Find in memos"
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
          <IconButton label="New memo" onClick={() => void newMemo([])}>
            <Plus size={15} />
          </IconButton>
          <DropMenu
            align="end"
            trigger={<Button disabled={!p.memos.length}>Save as…</Button>}
            items={[
              { label: "Word document", run: () => void saveReport({ kind: "memos" }, "Memos", "docx") },
              { label: "Excel workbook", run: () => void saveReport({ kind: "memos" }, "Memos", "xlsx") },
              { label: "CSV", run: () => void saveReport({ kind: "memos" }, "Memos", "csv") },
            ]}
          />
        </div>
        <div className="min-h-0 flex-1 overflow-auto px-1 pb-2">
          {list.map((m) => (
            <button
              key={m.id}
              type="button"
              aria-current={m.id === memo?.id}
              className={cx("row w-full flex-col items-stretch px-2 py-1.5 text-left -outline-offset-2")}
              onClick={() => set({ memoId: m.id })}
            >
              <span className="truncate font-serif text-14 font-[560]">{m.title}</span>
              <span className="line-clamp-2 font-serif text-13 text-ink-2">{m.body || "Empty"}</span>
              <span className="text-12 text-ink-3">{when(m.modified)}</span>
            </button>
          ))}
          {!!p.memos.length && !list.length && <p className="p-2 text-ink-2">No memo has these words.</p>}
        </div>
      </aside>
      <section aria-label="Memo" className="flex min-w-0 flex-1 bg-sheet">
        {!memo ? (
          <Empty
            title="No memos yet"
            text="Memos hold your own thinking. Link them to a passage, a code, a case or the whole project."
          >
            <Button look="main" onClick={() => void newMemo([])}>
              New memo
            </Button>
          </Empty>
        ) : (
          <div className="min-w-0 flex-1 overflow-auto">
            <div className="mx-auto flex max-w-[720px] flex-col px-8 py-6">
              <div className="flex items-center gap-2">
                <Draft
                  key={`${memo.id}t`}
                  value={memo.title}
                  aria-label="Title"
                  className="bare -ml-2 h-9 font-serif text-22"
                  onSave={(title) => save({ title })}
                />
                <IconButton
                  label="Remove this memo"
                  onClick={() => {
                    set({ memoId: null });
                    void run({ op: "deleteMemos", ids: [memo.id] }, `Memo “${memo.title}” removed.`);
                  }}
                >
                  <Trash size={15} />
                </IconButton>
              </div>
              <p className="mb-3 text-12 text-ink-2">
                {[
                  p.users.find((u) => u.id === memo.createdBy)?.name,
                  when(memo.created),
                  plural(memo.body.split(/\s+/).filter(Boolean).length, "word"),
                ]
                  .filter(Boolean)
                  .join(", ")}
              </p>
              <Draft
                key={`${memo.id}b`}
                area
                wait={1200}
                value={memo.body}
                aria-label="Text of the memo"
                placeholder="What do you notice?"
                className="bare -mx-2 field-sizing-content min-h-[260px] resize-none text-17 leading-[1.6]"
                onSave={(body) => save({ body })}
              />
              <Links memo={memo} />
            </div>
          </div>
        )}
      </section>
    </>
  );
}
