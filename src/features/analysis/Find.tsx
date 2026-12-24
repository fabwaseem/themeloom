// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useDeferredValue, useMemo, useRef, useState } from "react";
import { Filters, noFilter, ready } from "@/components/Filters";
import { CodeField } from "@/components/Pick";
import { Button, Check, Choice, cx, Empty, Field } from "@/components/ui";
import { applyCodes, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { api, type Filter, type FindQuery, type Found, type Hit } from "@/lib/ipc";
import { jump, set, useUi } from "@/lib/store";
import { Head, Panel, Result, SaveAs } from "./parts";

type Order = "source" | "left" | "right";
const back = (s: string) => s.trim().toLowerCase().split(/\s+/).reverse().join(" ");

function List({ d, order }: { d: Found; order: Order }) {
  const p = useProject();
  const box = useRef<HTMLDivElement>(null);
  const hits = useMemo(() => {
    if (order === "source") return d.hits;
    const key = (h: Hit) => (order === "left" ? back(h.left) : h.right.trim().toLowerCase());
    return d.hits
      .map((h) => ({ h, k: key(h) }))
      .sort((a, b) => a.k.localeCompare(b.k))
      .map((x) => x.h);
  }, [d, order]);
  const v = useVirtualizer({
    count: hits.length,
    getScrollElement: () => box.current,
    estimateSize: () => 30,
    overscan: 20,
  });
  return (
    <div ref={box} className="min-h-0 flex-1 overflow-auto">
      <div className="relative" style={{ height: v.getTotalSize() }}>
        {v.getVirtualItems().map((i) => {
          const h = hits[i.index] as Hit;
          return (
            <button
              key={i.key}
              type="button"
              title="Show in the text"
              className="absolute inset-x-0 grid grid-cols-[minmax(90px,150px)_1fr_auto_1fr] items-baseline border-b px-5 pt-1 text-left font-serif text-[15px] -outline-offset-2 hover:bg-hover"
              style={{ transform: `translateY(${i.start}px)`, height: 30 }}
              onClick={() => jump(h.sourceId, { start: h.start, end: h.end })}
            >
              <span className="truncate pr-3 font-sans text-12 text-ink-2">
                {p.sources.find((s) => s.id === h.sourceId)?.name}
              </span>
              {/* Cut at the far end, so the words beside the match always show. */}
              <span className="truncate text-right whitespace-pre text-ink-2" dir="rtl">
                <bdi dir="ltr">{h.left.trimEnd()}</bdi>
              </span>
              {/* The space before the match would hang out of the line, so it belongs to the match. */}
              <span className={cx("font-[650] whitespace-pre", /\s$/.test(h.left) && "pl-[0.26em]")}>
                {h.hit}
              </span>
              <span className="truncate whitespace-pre text-ink-2">{h.right}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
}

export function Find() {
  const p = useProject();
  const term = useUi((s) => s.findTerm);
  const late = useDeferredValue(term);
  const [whole, setWhole] = useState(false);
  const [exact, setExact] = useState(false);
  const [codes, setCodes] = useState<string[]>([]);
  const [filter, setFilter] = useState<Filter>(noFilter);
  const [order, setOrder] = useState<Order>("source");
  const [as, setAs] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const query: FindQuery = {
    term: late.trim(),
    wholeWord: whole,
    matchCase: exact,
    codes,
    subcodes: true,
    filter: ready(filter),
    limit: 5000,
  };
  const q = useQuery({
    queryKey: ["p", "find", query],
    queryFn: () => api.find(query),
    enabled: !!query.term,
    placeholderData: (d) => d,
  });
  const code = p.codes.find((c) => c.id === as[0]);
  return (
    <>
      <Panel>
        <Field label="Word or phrase">
          {(id) => (
            <input
              id={id}
              // biome-ignore lint/a11y/noAutofocus: the one field this view is about
              autoFocus
              className="input"
              value={term}
              onChange={(e) => set({ findTerm: e.target.value })}
            />
          )}
        </Field>
        <Check label="Whole words only" checked={whole} onChange={(e) => setWhole(e.target.checked)} />
        <Check label="Match capital letters" checked={exact} onChange={(e) => setExact(e.target.checked)} />
        <Field label="Inside quotes with">
          {() => (
            <CodeField
              label="Inside quotes with"
              value={codes}
              onChange={setCodes}
              placeholder="Whole texts"
            />
          )}
        </Field>
        <div className="border-t pt-3">
          <Filters value={filter} onChange={setFilter} />
        </div>
        {!!q.data?.total && query.term && (
          <div className="flex flex-col gap-2 border-t pt-3">
            <Field label="Code every match as" hint="Only the found words are coded.">
              {() => (
                <CodeField
                  label="Code every match as"
                  value={as.slice(0, 1)}
                  onChange={(v) => setAs(v.slice(-1))}
                  placeholder="Choose a code"
                />
              )}
            </Field>
            <Button
              className="self-start"
              disabled={!code?.codable || busy || q.data.total > 500}
              onClick={async () => {
                setBusy(true);
                for (const h of q.data?.hits ?? [])
                  if (
                    !(await applyCodes({ sourceId: h.sourceId, start: h.start, end: h.end }, [
                      as[0] as string,
                    ]))
                  )
                    break;
                setBusy(false);
              }}
            >
              Code {plural(q.data.total, "match", "matches")}
            </Button>
          </div>
        )}
      </Panel>
      <section className="flex min-w-0 flex-1 flex-col">
        <Head
          title={query.term ? `“${query.term}” in context` : "A word in context"}
          note={
            query.term
              ? q.data
                ? plural(q.data.total, "place")
                : "Searching"
              : "See every use of a word with what stands before and after it."
          }
        >
          <Choice
            label="Order"
            value={order}
            options={[
              { value: "source", label: "By source" },
              { value: "left", label: "By words before" },
              { value: "right", label: "By words after" },
            ]}
            onChange={setOrder}
          />
          <SaveAs
            wanted={{ kind: "find", query }}
            name={`${query.term} in context`}
            disabled={!query.term || !q.data?.total}
          />
        </Head>
        {query.term ? (
          <Result q={q}>
            {(d) =>
              d.hits.length ? (
                <List d={d} order={order} />
              ) : (
                <Empty
                  title={`“${query.term}” was not found`}
                  text="Check the spelling, or take away a limit."
                />
              )
            }
          </Result>
        ) : (
          <Empty
            title="Type a word or phrase"
            text="Quotes and apostrophes of any style are treated alike."
          />
        )}
      </section>
    </>
  );
}
