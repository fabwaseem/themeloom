// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { MagnifyingGlass } from "@phosphor-icons/react";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { Dialog, Thread } from "@/components/ui";
import { addSources, exportProject, history, leaveProject, saveReport, useProject } from "@/lib/actions";
import { pathOf } from "@/lib/codes";
import { keysFor } from "@/lib/platform";
import { dismiss, emptyQuery, go, jump, set, show } from "@/lib/store";
import { print } from "./App";
import { VIEWS } from "./TitleBar";

type Entry = {
  key: string;
  kind: string;
  name: string;
  more?: string;
  colour?: string;
  keys?: string;
  run: () => void;
};

/** Letters in order, with whole words and beginnings first. */
function rank(name: string, want: string) {
  const n = name.toLowerCase();
  if (n.startsWith(want)) return 0;
  const at = n.indexOf(want);
  if (at > 0) return /\W/.test(n[at - 1] as string) ? 1 : 2;
  return want.split(/\s+/).every((w) => n.includes(w)) ? 3 : 9;
}

export function Palette() {
  const p = useProject();
  const [text, setText] = useState("");
  const want = useDeferredValue(text.trim().toLowerCase());
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const all = useMemo<Entry[]>(() => {
    const cmd = (name: string, run: () => void, keys?: string): Entry => ({
      key: name,
      kind: "Command",
      name,
      run,
      keys,
    });
    return [
      ...VIEWS.map((v, i) => cmd(`Open ${v.label}`, () => go(v.view), `Ctrl+${i + 1}`)),
      cmd("Add sources…", () => void addSources(), "Ctrl+O"),
      cmd("Type or paste a text…", () => show({ type: "newText" })),
      cmd("Replace names…", () => show({ type: "names" })),
      cmd("Undo", () => void history("undo"), "Ctrl+Z"),
      cmd("Redo", () => void history("redo"), "Ctrl+Y"),
      cmd("Print this text", print, "Ctrl+P"),
      cmd("Export for other programs (.qdpx)…", () => void exportProject()),
      cmd(
        "Save codebook as a document…",
        () => void saveReport({ kind: "codebook" }, `${p.project.name} codebook`),
      ),
      cmd(
        "Save all memos as a document…",
        () => void saveReport({ kind: "memos" }, `${p.project.name} memos`),
      ),
      cmd("Save an evidence pack…", () => show({ type: "pack" })),
      cmd("Check the quotations in a manuscript…", () => go("findings", { desk: "draft" })),
      cmd("Record of decisions", () => go("findings", { desk: "decisions" })),
      cmd("Add a colleague's coding…", () => show({ type: "colleague" })),
      cmd("Backups…", () => show({ type: "backups" })),
      cmd("All projects", () => void leaveProject()),
      cmd("Settings…", () => show({ type: "settings" }), "Ctrl+,"),
      cmd("Keyboard shortcuts", () => show({ type: "shortcuts" }), "F1"),
      ...p.sources.map((s) => ({ key: s.id, kind: "Source", name: s.name, run: () => jump(s.id) })),
      ...p.codes.map((c) => ({
        key: c.id,
        kind: "Quotes for code",
        name: c.name,
        more: pathOf(p.codes, c.id).slice(0, -1).join(" › "),
        colour: c.colour,
        run: () => go("quotes", { query: { ...emptyQuery, any: [c.id] } }),
      })),
      ...p.cases.map((c) => ({
        key: c.id,
        kind: "Case",
        name: c.name,
        run: () => go("cases", { caseId: c.id }),
      })),
      ...p.findings.map((f) => ({
        key: f.id,
        kind: "Finding",
        name: f.claim,
        run: () => go("findings", { desk: "findings", findingId: f.id }),
      })),
      ...p.memos.map((m) => ({
        key: m.id,
        kind: "Memo",
        name: m.title,
        run: () => go("memos", { memoId: m.id }),
      })),
    ];
  }, [p]);
  const found = useMemo(() => {
    const hits = !want
      ? all.filter((e) => e.kind === "Command" || e.kind === "Source")
      : all
          .map((e, i) => ({ e, i, r: rank(e.name, want) }))
          .filter((x) => x.r < 9)
          .sort((a, b) => a.r - b.r || a.i - b.i)
          .map((x) => x.e);
    const search: Entry[] = want
      ? [
          {
            key: "find",
            kind: "Texts",
            name: `Search all texts for “${text.trim()}”`,
            run: () => go("analysis", { tab: "find", findTerm: text.trim() }),
          },
        ]
      : [];
    return [...hits.slice(0, 80), ...search];
  }, [all, want, text]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new word starts at the top
  useEffect(() => setAt(0), [want]);
  useEffect(() => {
    list.current?.querySelector(`[data-n="${at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const choose = (e?: Entry) => {
    if (!e) return;
    dismiss();
    set({ picking: null });
    e.run();
  };
  return (
    <Dialog title="Go to anything" width={600} height={440} plain>
      <div className="flex h-11 shrink-0 items-center gap-2 border-b px-3">
        <MagnifyingGlass size={15} className="text-ink-2" />
        <input
          data-first
          className="h-full flex-1 bg-transparent text-14 select-text focus-visible:outline-none"
          placeholder="Source, code, case, memo or command"
          role="combobox"
          aria-label="Go to anything"
          aria-expanded
          aria-controls="palette"
          aria-activedescendant={`palette-${at}`}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            const d = { ArrowDown: 1, ArrowUp: -1, PageDown: 10, PageUp: -10 }[e.key];
            if (d) {
              e.preventDefault();
              setAt(Math.max(0, Math.min(found.length - 1, at + d)));
            }
            if (e.key === "Enter") {
              e.preventDefault();
              choose(found[at]);
            }
          }}
        />
      </div>
      <div
        ref={list}
        id="palette"
        role="listbox"
        aria-label="Results"
        className="min-h-0 flex-1 overflow-auto p-1"
      >
        {found.map((e, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the keys are handled by the field above
          <div
            key={`${e.kind}${e.key}`}
            id={`palette-${i}`}
            data-n={i}
            role="option"
            tabIndex={-1}
            aria-selected={i === at}
            className="row gap-2 px-2"
            onPointerMove={() => i !== at && setAt(i)}
            onClick={() => choose(e)}
          >
            {e.colour && <Thread colour={e.colour} />}
            <span className="truncate">{e.name}</span>
            {e.more && <span className="truncate text-12 text-ink-3">{e.more}</span>}
            <span className="ml-auto shrink-0 text-12 text-ink-3">
              {(e.keys && keysFor(e.keys)) ?? (e.kind === "Command" ? "" : e.kind)}
            </span>
          </div>
        ))}
      </div>
    </Dialog>
  );
}
