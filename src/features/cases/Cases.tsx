// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus, Trash } from "@phosphor-icons/react";
import { Button, cx, Draft, DropMenu, Empty, IconButton } from "@/components/ui";
import { editCase, run, saveReport, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { emptyQuery, go, jump, set, show, useUi } from "@/lib/store";
import { MemoLinks } from "../read/Inspector";
import { ValueField, Values } from "./Values";

const TYPES = {
  Text: "text",
  Integer: "whole number",
  Float: "number",
  Boolean: "yes or no",
  Date: "date",
  DateTime: "date and time",
};

export default function Cases() {
  const p = useProject();
  const caseId = useUi((s) => s.caseId);
  const one = p.cases.find((c) => c.id === caseId) ?? p.cases[0];
  const add = () =>
    void run({
      op: "saveCase",
      case: { id: "", name: `Case ${p.cases.length + 1}`, description: "", sort: p.cases.length },
    }).then((c) => c?.id && set({ caseId: c.id }));
  const sources = (id: string) => [
    ...new Set(p.caseLinks.filter((l) => l.caseId === id).map((l) => l.sourceId)),
  ];
  /** Letters in the longest value, so that text columns are as wide as they need to be. */
  const widest = (a: string) =>
    p.values.reduce((n, v) => (v.attributeId === a ? Math.max(n, v.value.length) : n), 0);
  return (
    <>
      <section aria-label="Cases" className="flex min-w-0 flex-1 flex-col bg-sheet">
        <header className="flex h-11 shrink-0 items-center gap-1.5 border-b px-4">
          <h1 className="mr-auto truncate font-serif text-17">Cases</h1>
          <Button onClick={add}>
            <Plus size={13} /> New case
          </Button>
          <Button onClick={() => show({ type: "attribute", id: null })}>
            <Plus size={13} /> New attribute
          </Button>
          <DropMenu
            align="end"
            trigger={<Button disabled={!p.cases.length}>Save as…</Button>}
            items={[
              { label: "Excel workbook", run: () => void saveReport({ kind: "cases" }, "Cases", "xlsx") },
              { label: "CSV", run: () => void saveReport({ kind: "cases" }, "Cases", "csv") },
              { label: "Word document", run: () => void saveReport({ kind: "cases" }, "Cases", "docx") },
            ]}
          />
        </header>
        {!p.cases.length ? (
          <Empty
            title="No cases yet"
            text="A case is a person, a team or a place in your study. Give cases attributes, such as age or role, and compare what they say."
          >
            <Button look="main" onClick={add}>
              New case
            </Button>
          </Empty>
        ) : (
          <div className="min-h-0 flex-1 overflow-auto">
            <table className="grid-table w-full">
              <thead>
                <tr>
                  <th className="left-0 z-3 min-w-[170px] px-4 py-1.5">Case</th>
                  {p.attributes.map((a) => (
                    <th
                      key={a.id}
                      style={{
                        minWidth:
                          a.type === "Text" ? Math.min(260, Math.max(110, 34 + 7.2 * widest(a.id))) : 118,
                      }}
                      className="px-1 py-0.5"
                    >
                      <button
                        type="button"
                        className="btn btn-plain max-w-[200px] justify-start text-ink"
                        title={`${a.name} (${TYPES[a.type]}). Click to change.`}
                        onClick={() => show({ type: "attribute", id: a.id })}
                      >
                        <span className="truncate">{a.name}</span>
                      </button>
                    </th>
                  ))}
                  <th className="px-3 py-1.5">Sources</th>
                </tr>
              </thead>
              <tbody>
                {p.cases.map((c) => (
                  <tr key={c.id} className={cx("hover:bg-hover", c.id === one?.id && "bg-press")}>
                    <td className="sticky left-0 z-1 bg-sheet p-0">
                      <button
                        type="button"
                        aria-current={c.id === one?.id}
                        className={cx(
                          "block h-8 w-full truncate leading-8 px-4 text-left font-serif text-[15px] -outline-offset-2",
                          c.id === one?.id ? "bg-press" : "hover:bg-hover",
                        )}
                        onClick={() => set({ caseId: c.id })}
                      >
                        {c.name}
                      </button>
                    </td>
                    {p.attributes.map((a) => (
                      <td key={a.id} className="px-1">
                        <ValueField a={a} target={{ kind: "case", id: c.id }} bare />
                      </td>
                    ))}
                    <td className="px-3 whitespace-nowrap text-ink-2">{sources(c.id).length || ""}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
      {one && (
        <aside
          aria-label="Case"
          className="flex w-[300px] shrink-0 flex-col gap-4 overflow-auto border-l bg-panel p-3"
        >
          <div className="flex items-start gap-1">
            <Draft
              key={`${one.id}n`}
              value={one.name}
              aria-label="Name of the case"
              className="bare -ml-2 font-serif text-17"
              onSave={(name) => void editCase(one.id, { name })}
            />
            <IconButton
              label="Remove this case"
              onClick={() => {
                set({ caseId: null });
                void run(
                  { op: "deleteCases", ids: [one.id] },
                  `Case “${one.name}” removed. Its texts and codes stay.`,
                );
              }}
            >
              <Trash size={15} />
            </IconButton>
          </div>
          <Draft
            key={`${one.id}d`}
            area
            rows={3}
            value={one.description}
            aria-label="Description"
            placeholder="Who or what this is"
            onSave={(description) => void editCase(one.id, { description })}
          />
          <Values target={{ kind: "case", id: one.id }} />
          <section>
            <div className="flex items-center">
              <h2 className="flex-1">Sources</h2>
              <DropMenu
                align="end"
                trigger={<Button look="plain">Link…</Button>}
                items={p.sources.map((s) => {
                  const l = p.caseLinks.find(
                    (x) => x.caseId === one.id && x.sourceId === s.id && !x.selectionId,
                  );
                  return {
                    label: s.name,
                    checked: !!l,
                    run: () =>
                      void run(
                        l
                          ? { op: "unlinkCase", ids: [l.id] }
                          : { op: "linkCase", caseId: one.id, sourceId: s.id, place: null },
                      ),
                  };
                })}
              />
            </div>
            {sources(one.id).map((id) => {
              const s = p.sources.find((x) => x.id === id);
              const links = p.caseLinks.filter((l) => l.caseId === one.id && l.sourceId === id);
              const parts = links.filter((l) => l.selectionId).length;
              return s ? (
                <button
                  key={id}
                  type="button"
                  className="row w-full gap-2 px-1.5 text-left"
                  onClick={() => jump(id)}
                >
                  <span className="min-w-0 flex-1 truncate">{s.name}</span>
                  <span className="text-12 text-ink-3">
                    {parts === links.length ? plural(parts, "part") : "whole"}
                  </span>
                </button>
              ) : null;
            })}
          </section>
          <Button
            className="self-start"
            onClick={() =>
              go("quotes", { query: { ...emptyQuery, filter: { ...emptyQuery.filter, cases: [one.id] } } })
            }
          >
            All quotes of this case
          </Button>
          <MemoLinks kind="case" id={one.id} />
        </aside>
      )}
    </>
  );
}
