// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Filters, noFilter, ready } from "@/components/Filters";
import { PickMany, useCodeOptions } from "@/components/Pick";
import { Button, Check, cx, Empty, Field, Thread } from "@/components/ui";
import { useProject } from "@/lib/actions";
import { flat, tree } from "@/lib/codes";
import { percent, plural } from "@/lib/format";
import { type Agreement as A, type AgreementQuery, api, type Filter } from "@/lib/ipc";
import { emptyQuery, go, show } from "@/lib/store";
import { Head, Panel, Result, SaveAs } from "./parts";

const UNIT = { character: "character", sentence: "sentence", line: "paragraph" };
const three = (v: number) =>
  v.toLocaleString(undefined, { minimumFractionDigits: 3, maximumFractionDigits: 3 });
/** The sum shows more places than the result, so that anyone can check it with a calculator. */
const five = (v: number) =>
  v.toLocaleString(undefined, { minimumFractionDigits: 5, maximumFractionDigits: 5 });
/** One coder never used the code. The formula then gives 0, which says little. */
const unused = (a: A) => (a.both + a.onlyA === 0) !== (a.both + a.onlyB === 0);
const kappa = (a: A) => (a.kappa === null ? "not defined" : three(a.kappa));

/** The whole sum, with the numbers of the chosen row filled in. */
function Sum({
  r,
  name,
  a,
  b,
  unit,
  all,
}: {
  r: A;
  name: string;
  a: string;
  b: string;
  unit: string;
  all: boolean;
}) {
  const n = Math.max(1, r.n);
  const [sa, sb] = [(r.both + r.onlyA) / n, (r.both + r.onlyB) / n];
  const num = (v: number) => v.toLocaleString();
  const cell = "border px-2.5 py-1 text-right";
  return (
    <aside
      aria-label="How this was calculated"
      className="flex w-[340px] shrink-0 flex-col gap-3 overflow-auto border-l bg-panel p-4"
    >
      <h2 className="font-serif text-17 leading-[1.25]">{name}</h2>
      <p className="text-pretty text-ink-2">
        Each {unit} of text is one decision by each coder: coded or not. {plural(r.n, "decision")} were
        compared{all && ", one for each code"}.
      </p>
      <table className="w-full border-collapse bg-sheet">
        <thead>
          <tr>
            <th className={cell}>
              <span className="sr-only">Coder</span>
            </th>
            <th className={cell}>{b}: yes</th>
            <th className={cell}>{b}: no</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th className={cx(cell, "text-left")}>{a}: yes</th>
            <td className={cell}>{num(r.both)}</td>
            <td className={cell}>{num(r.onlyA)}</td>
          </tr>
          <tr>
            <th className={cx(cell, "text-left")}>{a}: no</th>
            <td className={cell}>{num(r.onlyB)}</td>
            <td className={cell}>{num(r.neither)}</td>
          </tr>
        </tbody>
      </table>
      <dl className="selectable flex flex-col gap-3">
        <div>
          <dt className="font-semibold">Agreement: {percent(r.observed, 1)}</dt>
          <dd className="text-ink-2">
            ({num(r.both)} + {num(r.neither)}) / {num(r.n)} = {five(r.observed)}
          </dd>
        </div>
        <div>
          <dt className="font-semibold">Expected by chance: {percent(r.chance, 1)}</dt>
          <dd className="text-ink-2">
            {a} coded {five(sa)} of the text, {b} coded {five(sb)}.
            <br />
            {five(sa)} × {five(sb)} + {five(1 - sa)} × {five(1 - sb)} = {five(r.chance)}
          </dd>
        </div>
        <div>
          <dt className="font-semibold">Cohen's kappa: {kappa(r)}</dt>
          <dd className="text-ink-2">
            {r.kappa === null
              ? "Both coders made the same choice for the whole text. Chance alone explains that, and the formula would divide by zero."
              : `(${five(r.observed)} − ${five(r.chance)}) / (1 − ${five(r.chance)}) = ${three(r.kappa)}`}
          </dd>
          {unused(r) && (
            <dd className="mt-1 text-pretty">
              Only {r.both + r.onlyA ? a : b} used this code here. Talk about it before you read anything into
              the number.
            </dd>
          )}
        </div>
      </dl>
      <p className="border-t pt-3 text-12 text-pretty text-ink-2">
        1 is full agreement and 0 is what chance would give. There is no agreed limit for “good”. Rare codes
        have a low kappa even when the coders mostly agree, so read it beside the percentage. Percentages by
        character are high for rare codes, because both coders leave most of the text uncoded.
      </p>
    </aside>
  );
}

export function Agreement() {
  const p = useProject();
  const options = useCodeOptions();
  const [a, setA] = useState(p.users[0]?.id ?? "");
  const [b, setB] = useState(p.users[1]?.id ?? "");
  const [unit, setUnit] = useState<AgreementQuery["unit"]>("character");
  const [chosen, setCodes] = useState<string[]>([]);
  const [subcodes, setSubcodes] = useState(false);
  const [both, setBoth] = useState(true);
  const [filter, setFilter] = useState<Filter>(noFilter);
  const [row, setRow] = useState<string>("all");
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    if (!p.users.some((u) => u.id === b)) setB(p.users.find((u) => u.id !== a)?.id ?? "");
  }, [p.users, a, b]);
  const order = flat(tree(p.codes)).map((n) => n.code);
  const codes = chosen.length ? chosen : order.filter((c) => c.codable).map((c) => c.id);
  const query: AgreementQuery = { a, b, codes, unit, subcodes, bothOnly: both, filter: ready(filter) };
  const q = useQuery({
    queryKey: ["p", "agreement", query],
    queryFn: () => api.compare(query),
    enabled: !!a && !!b && a !== b,
    placeholderData: (d) => d,
  });
  const who = (id: string) => p.users.find((u) => u.id === id);
  const names = [who(a)?.initials ?? "A", who(b)?.initials ?? "B"] as [string, string];
  if (p.users.length < 2)
    return (
      <Empty
        title="Two coders are needed"
        text="Let a colleague code the same texts in their own copy and add their work here. Or add a second coder in this project and switch between the two."
      >
        <Button look="main" onClick={() => show({ type: "colleague" })}>
          Add a colleague's coding…
        </Button>
        <Button className="h-[30px]" onClick={() => show({ type: "settings", page: "project" })}>
          Add a coder…
        </Button>
      </Empty>
    );
  const pick = (value: string, set: (v: string) => void, label: string) => (
    <Field label={label}>
      {(id) => (
        <select id={id} className="input" value={value} onChange={(e) => set(e.target.value)}>
          {p.users.map((u) => (
            <option key={u.id} value={u.id}>
              {u.name}
            </option>
          ))}
        </select>
      )}
    </Field>
  );
  const data = q.data;
  const used = data?.rows.filter((r) => r.all.both + r.all.onlyA + r.all.onlyB > 0) ?? [];
  const at = used.find((r) => r.codeId === row);
  const part = open && at?.sources.find((s) => s.sourceId === open);
  const source = (id: string) => p.sources.find((s) => s.id === id)?.name ?? "";
  const cells = (r: A) => (
    <>
      <td className="px-3 text-right">{r.both.toLocaleString()}</td>
      <td className="px-3 text-right">{r.onlyA.toLocaleString()}</td>
      <td className="px-3 text-right">{r.onlyB.toLocaleString()}</td>
      <td className="px-3 text-right">{percent(r.observed, 1)}</td>
      <td
        className="px-3 text-right font-semibold"
        title={unused(r) ? "Only one of the two used this code, so kappa is 0." : undefined}
      >
        {r.kappa === null ? <span className="font-[450] text-ink-3">not defined</span> : three(r.kappa)}
      </td>
    </>
  );
  return (
    <>
      <Panel>
        {pick(a, setA, "Coder")}
        {pick(b, setB, "Compared with")}
        <Field label="One decision for each">
          {(id) => (
            <select
              id={id}
              className="input"
              value={unit}
              onChange={(e) => setUnit(e.target.value as AgreementQuery["unit"])}
            >
              <option value="character">Character</option>
              <option value="sentence">Sentence</option>
              <option value="line">Paragraph</option>
            </select>
          )}
        </Field>
        <Field label="Codes">
          {() => (
            <PickMany label="Codes" options={options} value={chosen} onChange={setCodes} none="All codes" />
          )}
        </Field>
        <Check
          label="Include codes inside"
          checked={subcodes}
          onChange={(e) => setSubcodes(e.target.checked)}
        />
        <Check
          label="Only sources that both have coded"
          checked={both}
          onChange={(e) => setBoth(e.target.checked)}
        />
        <div className="border-t pt-3">
          <Filters value={{ ...filter, users: [] }} onChange={setFilter} coders={false} />
        </div>
      </Panel>
      {a === b ? (
        <Empty title="Choose two different coders" />
      ) : (
        <>
          <section className="flex min-w-0 flex-1 flex-col">
            <Head
              title="Agreement between two coders"
              note={
                data
                  ? `Compared on ${data.sources.map(source).join(", ") || "no source"}.${data.skipped.length ? ` ${plural(data.skipped.length, "source was", "sources were")} left out, because only one of the two coded there.` : ""}${data.apart.length ? ` ${data.apart.map(source).join(", ")}: no text, so shown under each code and not added to the totals.` : ""}`
                  : "Comparing"
              }
            >
              <SaveAs wanted={{ kind: "agreement", query }} name="Coder agreement" disabled={!used.length} />
            </Head>
            <Result q={q}>
              {(d) =>
                !used.length ? (
                  <Empty
                    title="Nothing to compare yet"
                    text="Both coders need to code at least one of the same texts."
                  />
                ) : (
                  <div className="min-h-0 flex-1 overflow-auto">
                    <table className="grid-table w-full">
                      <thead>
                        <tr>
                          <th className="px-5 py-1.5">Code</th>
                          <th className="px-3 text-right">Both</th>
                          <th className="px-3 text-right">Only {names[0]}</th>
                          <th className="px-3 text-right">Only {names[1]}</th>
                          <th className="px-3 text-right">Agreement</th>
                          <th className="px-3 text-right">Kappa</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr
                          className={cx("h-9 hover:bg-hover", row === "all" && "bg-press")}
                          onClick={() => {
                            setRow("all");
                            setOpen(null);
                          }}
                        >
                          <td className="px-5">
                            <button type="button" className="font-semibold">
                              All codes together
                            </button>
                            {d.meanKappa !== null && (
                              <span className="ml-2 text-12 text-ink-2">
                                mean kappa of the codes {three(d.meanKappa)}
                              </span>
                            )}
                          </td>
                          {cells(d.pooled)}
                        </tr>
                        {used.flatMap((r) => {
                          const c = p.codes.find((x) => x.id === r.codeId);
                          const on = row === r.codeId;
                          return [
                            <tr
                              key={r.codeId}
                              className={cx("h-8 hover:bg-hover", on && !open && "bg-press")}
                              onClick={() => {
                                setRow(r.codeId);
                                setOpen(null);
                              }}
                            >
                              <td className="px-5">
                                <button
                                  type="button"
                                  aria-expanded={on}
                                  className="flex items-center gap-2 text-left"
                                >
                                  <Thread colour={c?.colour ?? "#000000"} />
                                  {c?.name}
                                </button>
                              </td>
                              {cells(r.all)}
                            </tr>,
                            ...(on
                              ? r.sources.map((s) => (
                                  <tr
                                    key={r.codeId + s.sourceId}
                                    className={cx(
                                      "h-7 text-ink-2 hover:bg-hover",
                                      open === s.sourceId && "bg-press",
                                    )}
                                    onClick={() => setOpen(s.sourceId)}
                                  >
                                    <td className="pr-3 pl-11">
                                      <button type="button">{source(s.sourceId)}</button>
                                    </td>
                                    {cells(s.result)}
                                  </tr>
                                ))
                              : []),
                          ];
                        })}
                      </tbody>
                    </table>
                    {at && (
                      <div className="p-4">
                        <Button
                          onClick={() =>
                            go("quotes", {
                              query: {
                                ...emptyQuery,
                                any: [at.codeId],
                                subcodes,
                                filter: { ...emptyQuery.filter, users: [a, b], sources: d.sources },
                              },
                            })
                          }
                        >
                          Read the quotes of both coders
                        </Button>
                      </div>
                    )}
                  </div>
                )
              }
            </Result>
          </section>
          {data && used.length > 0 && (
            <Sum
              r={part ? part.result : at ? at.all : data.pooled}
              name={
                at
                  ? `${p.codes.find((c) => c.id === at.codeId)?.name}${part ? `, ${source(part.sourceId)}` : ""}`
                  : "All codes together"
              }
              a={names[0]}
              b={names[1]}
              unit={UNIT[unit]}
              all={!at}
            />
          )}
        </>
      )}
    </>
  );
}
