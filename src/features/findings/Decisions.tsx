// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown, CaretRight } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useMemo, useRef, useState } from "react";
import { Button, Check, cx, Draft, Empty } from "@/components/ui";
import { fail, refresh, settle } from "@/lib/actions";
import { plural, when } from "@/lib/format";
import { api, type Entry } from "@/lib/ipc";
import { Head, Result, SaveAs } from "../analysis/parts";

const KINDS: [string, string][] = [
  ["", "Everything"],
  ["code", "Codebook"],
  ["coding", "Coding"],
  ["theme", "Themes and groups"],
  ["finding", "Findings"],
  ["text", "Edited texts"],
  ["source", "Sources"],
  ["case", "Cases"],
];

export async function giveReason(seq: number, reason: string) {
  try {
    await settle();
    await api.giveReason(seq, reason);
    await refresh();
  } catch (e) {
    fail(e);
  }
}

function One({ e, plain }: { e: Entry; plain?: boolean }) {
  const [writing, setWriting] = useState(false);
  return (
    <div className={cx("border-b py-2.5", plain ? "" : "flex gap-4 px-5", e.undone && "text-ink-2")}>
      <div className={cx("text-12 text-ink-2", plain ? "" : "w-[128px] shrink-0 pt-px")}>
        {when(e.at)}
        {plain ? ", " : <br />}
        {e.user}
      </div>
      <div className="min-w-0 flex-1">
        <p className={cx("selectable max-w-[75ch] break-words", e.undone && "line-through")}>{e.what}</p>
        {(e.was || e.now) && (
          <dl className="selectable mt-1 grid max-w-[75ch] grid-cols-[auto_1fr] gap-x-3 font-serif text-14 leading-[1.45]">
            <dt className="text-ink-2">Before</dt>
            <dd className="line-clamp-4">{e.was || "Empty"}</dd>
            <dt className="text-ink-2">After</dt>
            <dd className="line-clamp-4">{e.now || "Empty"}</dd>
          </dl>
        )}
        {e.undone && <p className="text-12">Undone</p>}
        {e.reason || writing ? (
          <Draft
            area
            rows={1}
            autoFocus={writing && !e.reason}
            value={e.reason}
            aria-label="Reason"
            placeholder="Why was this decided?"
            className="bare -mx-2 mt-1 field-sizing-content max-w-[70ch] resize-none"
            onSave={(r) => void giveReason(e.seq, r)}
          />
        ) : (
          !e.undone &&
          ["code", "theme"].includes(e.kind) && (
            <button
              type="button"
              className="mt-0.5 text-12 text-ink-2 underline decoration-line-2 underline-offset-2 hover:text-ink"
              onClick={() => setWriting(true)}
            >
              Add a reason
            </button>
          )
        )}
      </div>
    </div>
  );
}

/** What happened to one code, in its place in the codebook. */
export function CodeHistory({ id }: { id: string }) {
  const [open, setOpen] = useState(false);
  const r = useQuery({ queryKey: ["p", "journal", id], queryFn: () => api.journal(id) });
  const list = (r.data ?? []).filter((e) => e.kind === "code").reverse();
  if (!list.length) return null;
  return (
    <section>
      <button
        type="button"
        aria-expanded={open}
        className="row -ml-1 gap-1 px-1 font-semibold"
        onClick={() => setOpen(!open)}
      >
        {open ? <CaretDown size={12} /> : <CaretRight size={12} />} {plural(list.length, "decision")} about
        this code
      </button>
      {open && list.map((e) => <One key={e.seq} e={e} plain />)}
    </section>
  );
}

type Line = { key: string; e: Entry; more: Entry[] };
/** Coding one passage after the other is one line until somebody opens it. */
function lines(list: Entry[]): Line[] {
  const out: Line[] = [];
  for (const e of list) {
    const last = out.at(-1);
    if (
      last &&
      e.kind === "coding" &&
      last.e.kind === "coding" &&
      e.undone === last.e.undone &&
      e.user === last.e.user &&
      e.at.slice(0, 10) === last.e.at.slice(0, 10)
    )
      last.more.push(e);
    else out.push({ key: String(e.seq), e, more: [] });
  }
  return out;
}

export function Decisions() {
  const [kind, setKind] = useState("");
  const [undone, setUndone] = useState(false);
  const [text, setText] = useState("");
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const r = useQuery({ queryKey: ["p", "journal"], queryFn: () => api.journal() });
  const rows = useMemo(() => {
    const want = text.trim().toLowerCase();
    return lines(
      [...(r.data ?? [])]
        .reverse()
        .filter(
          (e) =>
            (!kind || e.kind === kind) &&
            (undone || !e.undone) &&
            (!want || `${e.what} ${e.was} ${e.now} ${e.reason} ${e.user}`.toLowerCase().includes(want)),
        ),
    );
  }, [r.data, kind, undone, text]);
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => 64,
    overscan: 10,
    getItemKey: (i) => rows[i]?.key ?? i,
  });
  const hidden = (r.data ?? []).filter((e) => e.undone).length;
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <Head
        title="Record of decisions"
        note="Themeloom writes down every change to codes, coding, themes and findings. You add the reasons."
      >
        <input
          className="input w-[170px]"
          aria-label="Search the record"
          placeholder="Search"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <select
          className="input w-[160px]"
          aria-label="Kind of decision"
          value={kind}
          onChange={(e) => setKind(e.target.value)}
        >
          {KINDS.map(([k, l]) => (
            <option key={k} value={k}>
              {l}
            </option>
          ))}
        </select>
        {hidden > 0 && (
          <Check
            label={`Show ${hidden} undone`}
            checked={undone}
            onChange={(e) => setUndone(e.target.checked)}
          />
        )}
        <SaveAs wanted={{ kind: "decisions" }} name="Record of decisions" disabled={!r.data?.length} />
      </Head>
      <Result q={r}>
        {(all) =>
          rows.length ? (
            <div ref={box} className="min-h-0 flex-1 overflow-auto">
              <div className="relative" style={{ height: v.getTotalSize() }}>
                {v.getVirtualItems().map((i) => {
                  const l = rows[i.index] as Line;
                  return (
                    <div
                      key={i.key}
                      data-index={i.index}
                      ref={v.measureElement}
                      className="absolute inset-x-0 top-0"
                      style={{ transform: `translateY(${i.start}px)` }}
                    >
                      {l.more.length > 0 && !open.has(l.key) ? (
                        <div className="flex gap-4 border-b px-5 py-2.5">
                          <div className="w-[128px] shrink-0 pt-px text-12 text-ink-2">
                            {when(l.e.at)}
                            <br />
                            {l.e.user}
                          </div>
                          <button
                            type="button"
                            aria-expanded={false}
                            className="flex items-center gap-1 text-left hover:underline"
                            onClick={() => setOpen(new Set([...open, l.key]))}
                          >
                            <CaretRight size={12} /> {plural(l.more.length + 1, "coding step")}
                          </button>
                        </div>
                      ) : (
                        [l.e, ...l.more].map((e) => <One key={e.seq} e={e} />)
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          ) : all.length ? (
            <Empty title="No decision matches">
              <Button
                onClick={() => {
                  setText("");
                  setKind("");
                }}
              >
                Show everything
              </Button>
            </Empty>
          ) : (
            <Empty
              title="Nothing decided yet"
              text="Make, merge or define a code and it is written down here. In a project from another program, the record starts today."
            />
          )
        }
      </Result>
    </div>
  );
}
