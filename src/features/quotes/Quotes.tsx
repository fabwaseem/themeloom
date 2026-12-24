// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useDeferredValue, useMemo, useRef, useState } from "react";
import { Filters, filtered, ready } from "@/components/Filters";
import { CodeField } from "@/components/Pick";
import { Button, Check, Choice, DropMenu, Empty, Fault, Field, Spinner } from "@/components/ui";
import { saveReport, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { api, asError, type Query } from "@/lib/ipc";
import { emptyQuery, go, set, useUi } from "@/lib/store";
import { QuoteRow } from "./QuoteRow";

/** The question in words, so a complicated one can be checked at a glance. */
function useSentence(q: Query) {
  const { codes } = useProject();
  const names = (ids: string[]) =>
    ids.map((i) => codes.find((c) => c.id === i)?.name).filter(Boolean) as string[];
  const list = (a: string[], word: string) =>
    a.length < 2 ? a.join("") : `${a.slice(0, -1).join(", ")} ${word} ${a.at(-1)}`;
  const parts = [q.any.length ? `coded ${list(names(q.any), "or")}` : "with any code"];
  if (q.all.length) parts.push(`that also carry ${list(names(q.all), "and")}`);
  if (q.none.length) parts.push(`without ${list(names(q.none), "or")}`);
  if (q.near.length)
    parts.push(
      `${q.nearBy === "source" ? "in the same source as" : q.nearBy === "line" ? "in the same paragraph as" : `within ${plural(q.nearWords, "word")} of`} ${list(names(q.near), "or")}`,
    );
  if (q.text.trim()) parts.push(`with the words “${q.text.trim()}”`);
  if (q.examples) parts.push("marked as typical examples");
  return `Quotes ${parts.join(", ")}${filtered(q.filter) ? ", within your limits" : ""}`;
}

export default function Quotes() {
  const p = useProject();
  const query = useUi((s) => s.query);
  const put = (q: Partial<Query>) => set((s) => ({ query: { ...s.query, ...q } }));
  const late = useDeferredValue(query);
  const ask = { ...late, filter: ready(late.filter) };
  const r = useQuery({
    queryKey: ["p", "quotes", ask],
    queryFn: () => api.retrieve(ask),
    placeholderData: (d) => d,
  });
  const [order, setOrder] = useState<"source" | "code">("source");
  const sentence = useSentence(query);
  const rows = useMemo(() => {
    const list = r.data ?? [];
    if (order === "source")
      return list.map((q) => ({ q, key: q.selectionId || `${q.place.sourceId}${q.place.start}` }));
    // One entry for each code, as in a printed code report.
    const by = new Map(p.codes.map((c, i) => [c.id, i]));
    return list
      .flatMap((q) =>
        [...new Set(q.codes.map((c) => c.codeId))].map((c) => ({
          q,
          c,
          key: `${c}${q.selectionId}${q.place.start}`,
        })),
      )
      .sort((a, b) => (by.get(a.c) ?? 0) - (by.get(b.c) ?? 0));
  }, [r.data, order, p.codes]);
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => 96,
    overscan: 8,
    getItemKey: (i) => rows[i]?.key ?? i,
  });
  const words = (r.data ?? []).reduce((n, q) => n + q.text.split(/\s+/).filter(Boolean).length, 0);
  const plain = JSON.stringify(query) === JSON.stringify(emptyQuery);
  return (
    <>
      <aside
        aria-label="Question"
        className="flex w-[272px] shrink-0 flex-col gap-3 overflow-auto border-r bg-panel p-3"
      >
        <Field label="With any of these codes">
          {() => (
            <CodeField
              label="With any of these codes"
              value={query.any}
              onChange={(any) => put({ any })}
              placeholder="Every code"
            />
          )}
        </Field>
        <Field label="And also">
          {() => <CodeField label="And also" value={query.all} onChange={(all) => put({ all })} />}
        </Field>
        <Field label="But not">
          {() => <CodeField label="But not" value={query.none} onChange={(none) => put({ none })} />}
        </Field>
        <Field label="Near">
          {() => <CodeField label="Near" value={query.near} onChange={(near) => put({ near })} />}
        </Field>
        {query.near.length > 0 && (
          <div className="flex gap-1.5">
            <select
              className="input"
              aria-label="How near"
              value={query.nearBy}
              onChange={(e) => put({ nearBy: e.target.value as Query["nearBy"] })}
            >
              <option value="line">In the same paragraph</option>
              <option value="words">Within some words</option>
              <option value="source">In the same source</option>
            </select>
            {query.nearBy === "words" && (
              <input
                className="input w-[64px]"
                type="number"
                min={0}
                max={500}
                aria-label="Number of words"
                value={query.nearWords}
                onChange={(e) => put({ nearWords: Math.max(0, Math.min(500, Number(e.target.value) || 0)) })}
              />
            )}
          </div>
        )}
        <Field label="With these words">
          {(id) => (
            <input
              id={id}
              className="input"
              value={query.text}
              onChange={(e) => put({ text: e.target.value })}
            />
          )}
        </Field>
        <div className="flex flex-col gap-1.5">
          <Check
            label="Include codes inside"
            checked={query.subcodes}
            onChange={(e) => put({ subcodes: e.target.checked })}
          />
          <Check
            label="Show only the shared words"
            hint="With “And also”: where the codes overlap."
            checked={query.shared}
            disabled={!query.all.length}
            onChange={(e) => put({ shared: e.target.checked })}
          />
          <Check
            label="Only typical examples"
            checked={query.examples}
            onChange={(e) => put({ examples: e.target.checked })}
          />
        </div>
        <div className="border-t pt-3">
          <Filters value={query.filter} onChange={(filter) => put({ filter })} />
        </div>
      </aside>
      <section aria-label="Quotes" className="flex min-w-0 flex-1 flex-col bg-sheet">
        <header className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 border-b px-5 py-2.5">
          <div className="min-w-[200px] flex-1">
            <h1 className="font-serif text-17 leading-[1.3] text-pretty">{sentence}</h1>
            <p className="text-12 text-ink-2" role="status">
              {r.data ? `${plural(r.data.length, "quote")}, ${plural(words, "word")}` : "Searching"}
            </p>
          </div>
          <Choice
            label="Order"
            value={order}
            options={[
              { value: "source", label: "By source" },
              { value: "code", label: "By code" },
            ]}
            onChange={setOrder}
          />
          <Button disabled={plain} onClick={() => set({ query: emptyQuery })}>
            Start over
          </Button>
          <DropMenu
            align="end"
            trigger={<Button disabled={!r.data?.length}>Save as…</Button>}
            items={[
              {
                label: "Word document",
                run: () => void saveReport({ kind: "quotes", query: ask }, "Quotes", "docx"),
              },
              {
                label: "Excel workbook",
                run: () => void saveReport({ kind: "quotes", query: ask }, "Quotes", "xlsx"),
              },
              { label: "CSV", run: () => void saveReport({ kind: "quotes", query: ask }, "Quotes", "csv") },
            ]}
          />
        </header>
        {r.error ? (
          <div className="p-5">
            <Fault
              error={asError(r.error)}
              action={<Button onClick={() => void r.refetch()}>Try again</Button>}
            />
          </div>
        ) : r.isPending ? (
          <div className="grid flex-1 place-items-center">
            <Spinner size={18} />
          </div>
        ) : rows.length === 0 ? (
          Object.keys(p.counts).length === 0 ? (
            <Empty title="Nothing is coded yet" text="Quotes appear here as soon as you code a passage.">
              <Button look="main" onClick={() => go("read")}>
                Go to the texts
              </Button>
            </Empty>
          ) : (
            <Empty
              title="No quote fits this question"
              text="Take away a code or a limit, or include the codes inside."
            >
              <Button onClick={() => set({ query: emptyQuery })}>Start over</Button>
            </Empty>
          )
        ) : (
          <div ref={box} className="min-h-0 flex-1 overflow-auto">
            <div className="relative" style={{ height: v.getTotalSize() }}>
              {v.getVirtualItems().map((i) => {
                const row = rows[i.index] as { q: (typeof rows)[0]["q"]; c?: string };
                const head = row.c && (rows[i.index - 1] as { c?: string } | undefined)?.c !== row.c;
                return (
                  <div
                    key={i.key}
                    ref={v.measureElement}
                    data-index={i.index}
                    className="absolute inset-x-0"
                    style={{ transform: `translateY(${i.start}px)` }}
                  >
                    {head && (
                      <h2 className="border-b bg-panel px-5 py-1.5 font-serif text-14">
                        {p.codes.find((c) => c.id === row.c)?.name}
                      </h2>
                    )}
                    <QuoteRow q={row.q} />
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </section>
    </>
  );
}
