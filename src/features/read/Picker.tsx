// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus, Quotes } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { cx, Thread } from "@/components/ui";
import { applyCodes, useProject } from "@/lib/actions";
import { match, pathOf } from "@/lib/codes";
import { keysFor, mod } from "@/lib/platform";
import { set, useUi } from "@/lib/store";

export const backToText = () =>
  (
    document.querySelector<HTMLElement>(".cm-content") ??
    document.querySelector<HTMLElement>("[data-pane=page]")
  )?.focus({
    preventScroll: true,
  });

type Row = { key: string; run: () => Promise<unknown>; body: React.ReactNode };

/** Opens at the marked words. Type to find a code or to make one. */
export function Picker({ words }: { words: string }) {
  const picking = useUi((s) => s.picking);
  return picking ? <Open key={JSON.stringify(picking.place)} picking={picking} words={words} /> : null;
}

function Open({
  picking,
  words,
}: {
  picking: NonNullable<ReturnType<typeof useUi.getState>["picking"]>;
  words: string;
}) {
  const p = useProject();
  const heading = p.codes.find((c) => c.id === useUi.getState().codeId);
  const [text, setText] = useState(picking.typed);
  const [at, setAt] = useState(0);
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const close = () => {
    set({ picking: null });
    backToText();
  };
  const rows = useMemo<Row[]>(() => {
    const name = text.trim();
    const found = match(p.codes, text)
      .filter((c) => c.codable)
      .slice(0, 60);
    const exact = found.some((c) => c.name.toLowerCase() === name.toLowerCase());
    const out: Row[] = found.map((c) => ({
      key: c.id,
      run: () => applyCodes(picking.place, [c.id]),
      body: (
        <>
          <Thread colour={c.colour} />
          <span className="truncate">{c.name}</span>
          <span className="ml-auto max-w-[45%] shrink-[3] truncate text-12 text-ink-3">
            {pathOf(p.codes, c.id).slice(0, -1).join(" › ")}
          </span>
          {c.key && <span className="w-3 shrink-0 text-right text-12 text-ink-2">{c.key}</span>}
        </>
      ),
    }));
    if (name && !exact) {
      out.push({
        key: "new",
        run: () => applyCodes(picking.place, [], name),
        body: (
          <>
            <Plus size={13} className="shrink-0" />
            <span className="truncate">New code “{name}”</span>
          </>
        ),
      });
      if (heading)
        out.push({
          key: "inside",
          run: () => applyCodes(picking.place, [], name, heading.id),
          body: (
            <>
              <Plus size={13} className="shrink-0" />
              <span className="truncate">
                New code “{name}” inside {heading.name}
              </span>
            </>
          ),
        });
    }
    if (!name && words && words.length <= 80)
      out.unshift({
        key: "vivo",
        run: () => applyCodes(picking.place, [], `“${words}”`),
        body: (
          <>
            <Quotes size={13} className="shrink-0" />
            <span className="truncate">
              Use the words <span className="font-serif">“{words}”</span>
            </span>
            <span className="ml-auto shrink-0 text-12 text-ink-3">{keysFor("Ctrl+I")}</span>
          </>
        ),
      });
    return out;
  }, [p.codes, text, picking.place, words, heading]);
  // Without typing, the first code is chosen and not the words themselves.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new word starts at the top
  useEffect(() => setAt(rows[0]?.key === "vivo" && rows.length > 1 ? 1 : 0), [text]);
  useEffect(() => {
    list.current?.querySelector(`[data-n="${at}"]`)?.scrollIntoView({ block: "nearest" });
  }, [at]);
  useEffect(() => {
    const out = (e: PointerEvent) => !box.current?.contains(e.target as Node) && set({ picking: null });
    window.addEventListener("pointerdown", out, true);
    return () => window.removeEventListener("pointerdown", out, true);
  }, []);
  const choose = async (r: Row | undefined, more: boolean) => {
    if (!r) return;
    if (!more) close();
    await r.run();
    if (more) setText("");
  };
  const [W, H] = [320, 300];
  const { innerWidth: iw, innerHeight: ih } = window;
  const x = Math.max(8, Math.min(iw - W - 8, picking.at.x));
  const above = picking.at.y + H > ih - 34;
  const y = above ? Math.max(44, picking.at.y - H - 34) : picking.at.y + 4;
  return (
    <div
      ref={box}
      role="dialog"
      aria-label="Choose a code"
      className="popup fixed z-30 flex flex-col"
      style={{ left: x, top: y, width: W, maxHeight: H }}
    >
      <input
        // biome-ignore lint/a11y/noAutofocus: the picker opens because the user started to type
        autoFocus
        className="h-9 shrink-0 border-b bg-transparent px-3 text-14 select-text focus-visible:outline-none"
        placeholder="Find or name a code"
        aria-label="Code"
        role="combobox"
        aria-expanded
        aria-controls="picker"
        aria-activedescendant={`pick-${at}`}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
          if (d) {
            e.preventDefault();
            setAt((at + d + rows.length) % Math.max(1, rows.length));
          }
          if (e.key === "Enter") {
            e.preventDefault();
            void choose(rows[at], mod(e));
          }
          if (e.key === "Escape") {
            e.stopPropagation();
            close();
          }
          if (e.key === "Tab") {
            e.preventDefault();
            close();
          }
        }}
      />
      <div
        ref={list}
        id="picker"
        role="listbox"
        aria-label="Codes"
        className="min-h-0 flex-1 overflow-auto p-1"
      >
        {!rows.length && <p className="p-2 text-ink-2">No codes yet. Type a name to make the first one.</p>}
        {rows.map((r, i) => (
          // biome-ignore lint/a11y/useKeyWithClickEvents: the keys are handled by the field above
          <div
            key={r.key}
            id={`pick-${i}`}
            data-n={i}
            role="option"
            tabIndex={-1}
            aria-selected={i === at}
            className={cx("row gap-2 px-2")}
            onPointerMove={() => i !== at && setAt(i)}
            onClick={(e) => void choose(r, mod(e))}
          >
            {r.body}
          </div>
        ))}
      </div>
      <div className="shrink-0 border-t px-3 py-1 text-11 text-ink-3">
        Enter applies. {keysFor("Ctrl+Enter")} applies and stays open.
      </div>
    </div>
  );
}
