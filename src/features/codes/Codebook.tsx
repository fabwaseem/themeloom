// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Check, cx, Draft, DropMenu, Empty, Field, Splitter, Thread } from "@/components/ui";
import { editCode, fail, refresh, run, saveReport, settle, useInfo, useProject } from "@/lib/actions";
import { pathOf, under } from "@/lib/codes";
import { plural } from "@/lib/format";
import { api, type Code } from "@/lib/ipc";
import { emptyQuery, go, say, set, show, useUi } from "@/lib/store";
import { CodeHistory } from "../findings/Decisions";
import { QuoteRow } from "../quotes/QuoteRow";
import { MemoLinks } from "../read/Inspector";
import { CodeTree } from "./CodeTree";

async function exchange(which: "in" | "out", name: string) {
  try {
    if (which === "in") {
      const [path] = await api.pickFiles("qdc");
      if (!path) return;
      await settle();
      const n = await api.importCodebook(path);
      await refresh();
      say(n ? `${plural(n, "code")} added.` : "All codes of this file were here already.", { undo: n > 0 });
    } else {
      const path = await api.pickSave("qdc", `${name} codebook.qdc`);
      if (!path) return;
      await settle();
      await api.exportCodebook(path);
      say("Codebook saved.", { path });
    }
  } catch (e) {
    fail(e);
  }
}

function Detail({ code }: { code: Code }) {
  const p = useProject();
  const { dyes } = useInfo();
  const save = (c: Partial<Code>) => void editCode(code.id, c);
  const query = { ...emptyQuery, any: [code.id], subcodes: false };
  const quotes = useQuery({ queryKey: ["p", "quotes", query], queryFn: () => api.retrieve(query) });
  const list = [...(quotes.data ?? [])].sort(
    (a, b) =>
      Number(b.codes.some((c) => c.codeId === code.id && c.example)) -
      Number(a.codes.some((c) => c.codeId === code.id && c.example)),
  );
  const path = pathOf(p.codes, code.id).slice(0, -1);
  const inside = under(p.codes, code.id);
  const parents = p.codes.filter((c) => !inside.has(c.id));
  return (
    <div className="min-h-0 flex-1 overflow-auto">
      <div className="mx-auto max-w-[820px] px-8 py-6">
        <div className="flex items-center gap-2.5">
          <Thread colour={code.colour} hollow={!code.codable} size={24} />
          <Draft
            value={code.name}
            aria-label="Name of the code"
            className="bare -ml-1 h-9 font-serif text-22"
            onSave={(name) => save({ name })}
          />
        </div>
        {path.length > 0 && <p className="mt-0.5 text-ink-2">In {path.join(" › ")}</p>}
        <div className="mt-3 flex flex-wrap items-center gap-1" role="radiogroup" aria-label="Dye">
          {dyes.map(([name, hex]) => (
            <button
              key={hex}
              type="button"
              role="radio"
              aria-checked={hex === code.colour}
              aria-label={name}
              title={name}
              className={cx(
                "size-6 rounded-[3px] border-2 border-sheet p-0.5",
                hex === code.colour && "outline-2 outline-thread",
              )}
              style={{ background: hex }}
              onClick={() => save({ colour: hex })}
            />
          ))}
          <span className="ml-2 text-12 text-ink-2">
            {dyes.find((d) => d[1] === code.colour)?.[0] ?? "Imported colour"}
          </span>
        </div>
        <div className="mt-5 flex flex-col gap-4">
          <Field label="Definition">
            {(id) => (
              <Draft
                key={code.id}
                id={id}
                area
                rows={3}
                value={code.definition}
                placeholder="What this code stands for"
                onSave={(definition) => save({ definition })}
              />
            )}
          </Field>
          <div className="grid gap-4 min-[1000px]:grid-cols-2">
            <Field label="Use when">
              {(id) => (
                <Draft
                  key={code.id}
                  id={id}
                  area
                  rows={2}
                  value={code.useWhen}
                  onSave={(useWhen) => save({ useWhen })}
                />
              )}
            </Field>
            <Field label="Do not use when">
              {(id) => (
                <Draft
                  key={code.id}
                  id={id}
                  area
                  rows={2}
                  value={code.avoidWhen}
                  onSave={(avoidWhen) => save({ avoidWhen })}
                />
              )}
            </Field>
          </div>
          <div className="flex flex-wrap items-end gap-4">
            <Field label="Inside" className="w-[220px]">
              {(id) => (
                <select
                  id={id}
                  className="input"
                  value={code.parentId ?? ""}
                  onChange={(e) =>
                    void run(
                      { op: "moveCode", id: code.id, parentId: e.target.value || null, before: null },
                      `“${code.name}” moved.`,
                    )
                  }
                >
                  <option value="">Top of the codebook</option>
                  {parents.map((c) => (
                    <option key={c.id} value={c.id}>
                      {pathOf(p.codes, c.id).join(" › ")}
                    </option>
                  ))}
                </select>
              )}
            </Field>
            <Field label="Number key" className="w-[90px]">
              {(id) => (
                <select
                  id={id}
                  className="input"
                  value={code.key ?? ""}
                  onChange={(e) => void run({ op: "setKey", id: code.id, key: e.target.value || null })}
                >
                  <option value="">None</option>
                  {[1, 2, 3, 4, 5, 6, 7, 8, 9].map((k) => (
                    <option key={k}>{k}</option>
                  ))}
                </select>
              )}
            </Field>
            <div className="pb-1.5">
              <Check
                label="Can be applied to passages"
                checked={code.codable}
                onChange={(e) => save({ codable: e.target.checked })}
              />
            </div>
          </div>
          <CodeHistory id={code.id} />
          <MemoLinks kind="code" id={code.id} />
        </div>
      </div>
      <section className="mx-auto max-w-[820px] px-3 pb-10">
        <div className="flex items-center gap-2 border-b px-5 pb-1.5">
          <h2 className="flex-1">{plural(p.counts[code.id] ?? 0, "coding")}</h2>
          <Button onClick={() => show({ type: "merge", ids: [code.id] })}>Merge into…</Button>
          <Button disabled={!list.length} onClick={() => show({ type: "split", id: code.id })}>
            Split…
          </Button>
          <Button onClick={() => go("quotes", { query: { ...emptyQuery, any: [code.id] } })}>
            All quotes
          </Button>
        </div>
        {list.slice(0, 20).map((q) => (
          <QuoteRow key={q.selectionId} q={q} />
        ))}
        {!list.length && !quotes.isPending && (
          <p className="px-5 py-3 text-ink-2">
            {code.codable ? "Not used yet." : "This code is a heading for the codes inside it."}
          </p>
        )}
      </section>
    </div>
  );
}

export default function Codebook() {
  const p = useProject();
  const { codeId, panel } = useUi();
  const code = p.codes.find((c) => c.id === codeId) ?? p.codes.find((c) => c.codable) ?? p.codes[0];
  const [w, setW] = useState(Math.max(300, Math.abs(panel)));
  const name = p.project.name;
  return (
    <>
      <div className="flex shrink-0 flex-col bg-panel pt-1" style={{ width: Math.min(w, innerWidth * 0.42) }}>
        <CodeTree />
      </div>
      <Splitter
        axis="x"
        label="Width of the code list"
        onMove={(d) => setW((x) => Math.max(220, Math.min(560, x + d)))}
      />
      <section aria-label="Code" className="flex min-w-0 flex-1 flex-col bg-sheet">
        <div className="flex h-10 shrink-0 items-center justify-end gap-1.5 border-b bg-panel px-3">
          <span className="mr-auto truncate text-ink-2">{plural(p.codes.length, "code")}</span>
          <Button onClick={() => void exchange("in", name)}>Import .qdc…</Button>
          <DropMenu
            align="end"
            trigger={<Button disabled={!p.codes.length}>Save as…</Button>}
            items={[
              {
                label: "Word document",
                run: () => void saveReport({ kind: "codebook" }, `${name} codebook`, "docx"),
              },
              {
                label: "Excel workbook",
                run: () => void saveReport({ kind: "codebook" }, `${name} codebook`, "xlsx"),
              },
              { label: "CSV", run: () => void saveReport({ kind: "codebook" }, `${name} codebook`, "csv") },
              { label: "Codebook for other programs (.qdc)", run: () => void exchange("out", name) },
            ]}
          />
        </div>
        {code ? (
          <Detail key={code.id} code={code} />
        ) : (
          <Empty
            title="The codebook is empty"
            text="Codes you make while reading appear here. You can also start from a codebook of another project."
          >
            <Button
              look="main"
              onClick={() =>
                void run({ op: "createCode", name: "New code", parentId: null, colour: null }).then(
                  (c) => c?.id && set({ codeId: c.id }),
                )
              }
            >
              New code
            </Button>
          </Empty>
        )}
      </section>
    </>
  );
}
