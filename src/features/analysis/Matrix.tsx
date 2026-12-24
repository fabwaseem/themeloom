// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { type ReactNode, useRef, useState } from "react";
import { Filters, filtered, noFilter, ready } from "@/components/Filters";
import { PickMany, useCodeOptions } from "@/components/Pick";
import { Check, Choice, Empty, Field, Thread } from "@/components/ui";
import { useProject } from "@/lib/actions";
import { flat, pathOf, tree } from "@/lib/codes";
import { api, type Filter, type MatrixQuery } from "@/lib/ipc";
import { emptyQuery, go } from "@/lib/store";
import { Head, Panel, Result, SaveAs, shade, useful } from "./parts";

const MEASURE = { quotes: "quotes", words: "words in quotes", sources: "sources" };

export function Matrix() {
  const p = useProject();
  const options = useCodeOptions();
  const [codes, setCodes] = useState<string[]>([]);
  const [by, setBy] = useState(p.cases.length ? "cases" : "sources");
  const [measure, setMeasure] = useState<MatrixQuery["measure"]>("quotes");
  const [subcodes, setSubcodes] = useState(false);
  const [filter, setFilter] = useState<Filter>(noFilter);
  const order = flat(tree(p.codes)).map((n) => n.code);
  const query: MatrixQuery = {
    codes: useful(order, p.counts, codes),
    by,
    measure,
    subcodes,
    filter: ready(filter),
  };
  const q = useQuery({
    queryKey: ["p", "matrix", query],
    queryFn: () => api.matrix(query),
    placeholderData: (d) => d,
  });
  const attribute = p.attributes.find((a) => a.id === by);
  const open = (code: string, column: { id: string; name: string } | null) => {
    const f = { ...query.filter };
    if (column) {
      if (by === "cases") f.cases = [column.id];
      else if (by === "sources") f.sources = [column.id];
      else if (by === "groups") f.groups = [column.id];
      else if (by === "users") f.users = [column.id];
      else f.attributes = [...f.attributes, { attribute: by, op: "is", value: column.id }];
    }
    go("quotes", { query: { ...emptyQuery, any: [code], subcodes, filter: f } });
  };
  return (
    <>
      <Panel>
        <Field label="Columns">
          {(id) => (
            <select id={id} className="input" value={by} onChange={(e) => setBy(e.target.value)}>
              <option value="cases">Cases</option>
              <option value="sources">Sources</option>
              {p.sets.some((s) => s.kind === "group") && <option value="groups">Groups of sources</option>}
              {p.users.length > 1 && <option value="users">Coders</option>}
              {p.attributes.map((a) => (
                <option key={a.id} value={a.id}>
                  By {a.name.toLowerCase()}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Field label="Count">
          {() => (
            <Choice
              label="Count"
              value={measure}
              options={[
                { value: "quotes", label: "Quotes" },
                { value: "words", label: "Words" },
                { value: "sources", label: "Sources" },
              ]}
              onChange={setMeasure}
            />
          )}
        </Field>
        <Field label="Codes">
          {() => (
            <PickMany
              label="Codes"
              options={options}
              value={codes}
              onChange={setCodes}
              none="All codes in use"
            />
          )}
        </Field>
        <Check
          label="Include codes inside"
          checked={subcodes}
          onChange={(e) => setSubcodes(e.target.checked)}
        />
        <div className="border-t pt-3">
          <Filters value={filter} onChange={setFilter} />
        </div>
      </Panel>
      <section className="flex min-w-0 flex-1 flex-col">
        <Head
          title={`Codes by ${attribute ? attribute.name.toLowerCase() : { cases: "case", sources: "source", groups: "group", users: "coder" }[by]}`}
          note={`Numbers are ${MEASURE[measure]}. Click one to read them. The total counts each quote once${filtered(filter) ? ", within your limits" : ""}.`}
        >
          <SaveAs wanted={{ kind: "matrix", query }} name="Codes by case" disabled={!q.data?.rows.length} />
        </Head>
        <Result q={q}>
          {(d) => {
            const max = Math.max(0, ...d.rows.flatMap((r) => r.cells));
            if (!d.rows.length)
              return <Empty title="Nothing is coded yet" text="The table fills as you code your texts." />;
            if (!d.columns.length)
              return (
                <Empty
                  title="No columns"
                  text={
                    attribute
                      ? `No case has a value for ${attribute.name.toLowerCase()} yet.`
                      : "There is nothing to compare here yet."
                  }
                />
              );
            return (
              <Scroll rows={d.rows.length}>
                {(shown, top, below) => (
                  <table className="grid-table" aria-rowcount={d.rows.length + 1}>
                    <thead>
                      <tr>
                        <th className="left-0 z-3 w-[280px] min-w-[210px] px-5 py-2">Code</th>
                        {d.columns.map((c) => (
                          <th
                            key={c.id}
                            className="max-w-[120px] min-w-[66px] px-2 py-2 text-right align-bottom"
                          >
                            <span className="line-clamp-2 break-words">
                              {attribute?.type === "Boolean" ? (c.name === "true" ? "Yes" : "No") : c.name}
                            </span>
                          </th>
                        ))}
                        <th className="min-w-[66px] px-3 py-2 text-right">Total</th>
                      </tr>
                    </thead>
                    <tbody>
                      {top > 0 && <tr aria-hidden style={{ height: top }} />}
                      {shown.map((n) => {
                        const r = d.rows[n] as (typeof d.rows)[0];
                        const code = p.codes.find((c) => c.id === r.codeId);
                        return code ? (
                          <tr key={r.codeId} aria-rowindex={n + 2}>
                            <th
                              scope="row"
                              className="!top-auto left-0 !z-1 max-w-[280px] !border-line !bg-sheet px-5 !font-[450]"
                              title={pathOf(p.codes, code.id).join(" › ")}
                            >
                              <span className="flex items-center gap-2">
                                <Thread colour={code.colour} />
                                <span className="truncate">{code.name}</span>
                              </span>
                            </th>
                            {r.cells.map((v, i) => {
                              const column = d.columns[i] as (typeof d.columns)[0];
                              return (
                                <td key={column.id} className="p-px">
                                  <button
                                    type="button"
                                    disabled={!v}
                                    className="block h-[26px] w-full px-2 text-right hover:outline-2 hover:-outline-offset-1 hover:outline-thread disabled:outline-none"
                                    style={shade(v, max)}
                                    title={
                                      v
                                        ? `${code.name}, ${column.name}: ${v.toLocaleString()} ${MEASURE[measure]}`
                                        : undefined
                                    }
                                    onClick={() => open(code.id, column)}
                                  >
                                    {v ? v.toLocaleString() : "·"}
                                  </button>
                                </td>
                              );
                            })}
                            <td className="px-1 text-right">
                              <button
                                type="button"
                                className="h-[26px] w-full px-2 text-right font-semibold hover:underline"
                                onClick={() => open(code.id, null)}
                              >
                                {r.total.toLocaleString()}
                              </button>
                            </td>
                          </tr>
                        ) : null;
                      })}
                      {below > 0 && <tr aria-hidden style={{ height: below }} />}
                    </tbody>
                  </table>
                )}
              </Scroll>
            );
          }}
        </Result>
      </section>
    </>
  );
}

/** Draws only the rows in view. The space above and below stands in for the rest. */
function Scroll({
  rows,
  children,
}: {
  rows: number;
  children: (shown: number[], top: number, below: number) => ReactNode;
}) {
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({
    count: rows,
    getScrollElement: () => box.current,
    estimateSize: () => 28,
    overscan: 12,
  });
  const items = v.getVirtualItems();
  return (
    <div ref={box} className="min-h-0 flex-1 overflow-auto">
      {children(
        items.map((i) => i.index),
        items[0]?.start ?? 0,
        v.getTotalSize() - (items.at(-1)?.end ?? 0),
      )}
    </div>
  );
}
