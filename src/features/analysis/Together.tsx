// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useMemo, useRef, useState } from "react";
import { Filters, noFilter, ready } from "@/components/Filters";
import { PickMany, useCodeOptions } from "@/components/Pick";
import { Check, Choice, cx, Empty, Field, Thread } from "@/components/ui";
import { useProject } from "@/lib/actions";
import { flat, tree } from "@/lib/codes";
import { percent } from "@/lib/format";
import { api, type Code, type Filter, type Together as T } from "@/lib/ipc";
import { emptyQuery, go } from "@/lib/store";
import { Head, Panel, Result, SaveAs, shade, useful } from "./parts";

export function Together() {
  const p = useProject();
  const options = useCodeOptions();
  const [chosen, setCodes] = useState<string[]>([]);
  const [subcodes, setSubcodes] = useState(false);
  const [show, setShow] = useState<"counts" | "share">("counts");
  const [filter, setFilter] = useState<Filter>(noFilter);
  const order = flat(tree(p.codes)).map((n) => n.code);
  const codes = useful(order, p.counts, chosen);
  const f = ready(filter);
  const q = useQuery({
    queryKey: ["p", "together", codes, subcodes, f],
    queryFn: async () => ({ ...(await api.together(codes, subcodes, f)), codes }),
    placeholderData: (d) => d,
  });
  return (
    <>
      <Panel>
        <Field label="Show">
          {() => (
            <Choice
              label="Show"
              value={show}
              options={[
                { value: "counts", label: "Passages" },
                { value: "share", label: "Overlap" },
              ]}
              onChange={setShow}
            />
          )}
        </Field>
        <Field label="Codes">
          {() => (
            <PickMany
              label="Codes"
              options={options}
              value={chosen}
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
          title="Codes that occur together"
          note={
            show === "counts"
              ? "Passages that carry both codes. The diagonal counts all passages of one code. Click a number to read them."
              : "Text under both codes, as a share of the text under either code. Pictures are left out."
          }
        >
          <SaveAs
            wanted={{ kind: "together", codes, subcodes, filter: f }}
            name="Codes together"
            disabled={!codes.length}
          />
        </Head>
        <Result q={q}>
          {(d) => {
            const list = d.codes.map((id) => p.codes.find((c) => c.id === id));
            if (d.codes.length < 2)
              return (
                <Empty
                  title="Two codes are needed"
                  text="Use at least two codes in your texts to see where they meet."
                />
              );
            return (
              <Grid
                d={d}
                list={list}
                show={show}
                open={(a, b) =>
                  go("quotes", { query: { ...emptyQuery, any: [a], all: [b], subcodes, filter: f } })
                }
              />
            );
          }}
        </Result>
      </section>
    </>
  );
}

const [NAME, HEAD, CELL, LINE] = [240, 176, 32, 28];
/** Only the cells in view are drawn, because 180 codes make 32,400 of them. */
function Grid({
  d,
  list,
  show,
  open,
}: {
  d: T;
  list: (Code | undefined)[];
  show: "counts" | "share";
  open: (a: string, b: string) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const [at, setAt] = useState<[number, number] | null>(null);
  const base = { count: list.length, getScrollElement: () => box.current, overscan: 6 };
  const rows = useVirtualizer({ ...base, estimateSize: () => LINE, scrollMargin: HEAD });
  const columns = useVirtualizer({ ...base, horizontal: true, estimateSize: () => CELL, scrollMargin: NAME });
  const cells = show === "counts" ? d.counts : d.share;
  const max = useMemo(() => {
    let m = 0;
    cells.forEach((r, i) => {
      r.forEach((v, j) => {
        if (i !== j && v > m) m = v;
      });
    });
    return m;
  }, [cells]);
  const cols = columns.getVirtualItems();
  const lines = rows.getVirtualItems();
  const left = (cols[0]?.start ?? NAME) - NAME;
  const top = (lines[0]?.start ?? HEAD) - HEAD;
  const below = rows.getTotalSize() - ((lines.at(-1)?.end ?? HEAD) - HEAD);
  return (
    <div ref={box} className="min-h-0 flex-1 overflow-auto pb-6" onPointerLeave={() => setAt(null)}>
      <table
        className="grid-table table-fixed"
        style={{ width: NAME + list.length * CELL }}
        aria-rowcount={list.length + 1}
        aria-colcount={list.length + 1}
      >
        <colgroup>
          <col style={{ width: NAME }} />
          <col style={{ width: left }} />
          {cols.map((c) => (
            <col key={c.key} style={{ width: CELL }} />
          ))}
          <col />
        </colgroup>
        <thead>
          <tr style={{ height: HEAD }}>
            <th className="left-0 z-3">
              <span className="sr-only">Code</span>
            </th>
            <td className="sticky top-0 z-2 border-b border-line-2 bg-panel p-0" />
            {cols.map(({ index: j }) => {
              const c = list[j];
              return (
                <th key={c?.id} aria-colindex={j + 2} className="p-0 align-bottom">
                  <div className="flex w-8 items-end justify-center pb-1.5" style={{ height: HEAD }}>
                    <span
                      className={cx(
                        "max-h-[166px] rotate-180 truncate [text-orientation:sideways] [writing-mode:vertical-rl]",
                        at?.[1] === j ? "text-ink underline" : "font-[450] text-ink-2",
                      )}
                      title={c?.name}
                    >
                      {c?.name}
                    </span>
                  </div>
                </th>
              );
            })}
            <td className="sticky top-0 z-2 border-b border-line-2 bg-panel p-0" />
          </tr>
        </thead>
        <tbody>
          {top > 0 && (
            <tr aria-hidden style={{ height: top }}>
              <td />
            </tr>
          )}
          {lines.map(({ index: i }) => {
            const c = list[i];
            return (
              <tr key={c?.id} aria-rowindex={i + 2} style={{ height: LINE }}>
                <th scope="row" className="!top-auto left-0 !z-1 !border-line !bg-sheet px-5 !font-[450]">
                  <span className={cx("flex items-center gap-2", at?.[0] === i && "underline")}>
                    <Thread colour={c?.colour ?? "#000000"} />
                    <span className="truncate" title={c?.name}>
                      {c?.name}
                    </span>
                  </span>
                </th>
                <td className="p-0" />
                {cols.map(({ index: j }) => {
                  const other = list[j];
                  const v = cells[i]?.[j] ?? 0;
                  const text = show === "share" ? (v ? percent(v) : "") : v || "";
                  return (
                    <td
                      key={other?.id}
                      aria-colindex={j + 2}
                      className="p-px"
                      onPointerEnter={() => setAt([i, j])}
                    >
                      {i === j ? (
                        <span
                          className="grid h-[26px] w-[30px] place-items-center bg-panel text-12 text-ink-3"
                          title={`${c?.name}: ${d.counts[i]?.[i]} quotes`}
                        >
                          {show === "counts" ? d.counts[i]?.[i] : ""}
                        </span>
                      ) : (
                        <button
                          type="button"
                          disabled={!v}
                          aria-label={`${c?.name} and ${other?.name}: ${text || 0}`}
                          title={
                            v
                              ? `${c?.name} and ${other?.name}: ${d.counts[i]?.[j]} passages, ${percent(d.share[i]?.[j] ?? 0, 1)} overlap`
                              : undefined
                          }
                          className={cx(
                            "block h-[26px] w-[30px] text-center text-12 hover:outline-2 hover:-outline-offset-1 hover:outline-thread disabled:outline-none",
                            show === "share" && "text-11",
                          )}
                          style={shade(v, max)}
                          onClick={() => open(c?.id ?? "", other?.id ?? "")}
                        >
                          {text}
                        </button>
                      )}
                    </td>
                  );
                })}
                <td className="p-0" />
              </tr>
            );
          })}
          {below > 0 && (
            <tr aria-hidden style={{ height: below }}>
              <td />
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
