// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown, CaretRight, Plus } from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useMemo, useRef, useState } from "react";
import { ContextMenu, cx, IconButton, type Item, Thread } from "@/components/ui";
import { applyCodes, editCode, run, saveReport, useInfo, useProject } from "@/lib/actions";
import { flat, match, type Node, tree, under } from "@/lib/codes";
import { carry, dropTarget, useDrag } from "@/lib/drag";
import { plural } from "@/lib/format";
import type { Code } from "@/lib/ipc";
import { isDelete, mod } from "@/lib/platform";
import { emptyQuery, go, set, show, ui, useUi } from "@/lib/store";

const quotes = (id: string) => go("quotes", { query: { ...emptyQuery, any: [id] } });

/** Moves among brothers and sisters, or a level out or in. */
function moveBy(codes: Code[], code: Code, key: string) {
  const mates = codes.filter((c) => c.parentId === code.parentId);
  const i = mates.findIndex((c) => c.id === code.id);
  const parent = codes.find((c) => c.id === code.parentId);
  const to = (parentId: string | null, before: string | null) =>
    void run({ op: "moveCode", id: code.id, parentId, before }, `“${code.name}” moved.`);
  if (key === "ArrowUp" && i > 0) to(code.parentId, (mates[i - 1] as Code).id);
  if (key === "ArrowDown" && i < mates.length - 1) to(code.parentId, mates[i + 2]?.id ?? null);
  if (key === "ArrowLeft" && parent) {
    const uncles = codes.filter((c) => c.parentId === parent.parentId);
    to(parent.parentId, uncles[uncles.findIndex((c) => c.id === parent.id) + 1]?.id ?? null);
  }
  if (key === "ArrowRight" && i > 0) to((mates[i - 1] as Code).id, null);
}

export function useCodeMenu() {
  const p = useProject();
  const { dyes } = useInfo();
  return (code: Code, rename?: () => void): Item[] => {
    const place = ui().current;
    const n = p.counts[code.id] ?? 0;
    return [
      !!place && {
        label: "Apply to the marked passage",
        disabled: !code.codable,
        run: () => void applyCodes(place, [code.id]),
      },
      { label: "Show quotes", run: () => quotes(code.id) },
      { label: "Open in codebook", run: () => go("codebook", { codeId: code.id }) },
      null,
      !!rename && { label: "Rename", keys: "F2", run: rename },
      {
        label: "New code inside",
        run: () =>
          void run({ op: "createCode", name: "New code", parentId: code.id, colour: null }).then((c) => {
            if (!c?.id) return;
            set((s) => ({ codeId: c.id, folded: s.folded.filter((f) => f !== code.id) }));
            setTimeout(() => window.dispatchEvent(new CustomEvent("rename-code", { detail: c.id })), 60);
          }),
      },
      {
        label: "Dye",
        items: dyes.map(([name, hex]) => ({
          label: name,
          icon: <Thread colour={hex} />,
          checked: false,
          run: () => void editCode(code.id, { colour: hex }),
        })),
      },
      {
        label: "Number key",
        items: [
          ...["1", "2", "3", "4", "5", "6", "7", "8", "9"].map((k) => {
            const owner = p.codes.find((c) => c.key === k);
            return {
              label: owner && owner.id !== code.id ? `${k}, now ${owner.name}` : k,
              checked: code.key === k,
              run: () =>
                void run({ op: "setKey", id: code.id, key: k }, `Key ${k} now applies “${code.name}”.`),
            };
          }),
          null,
          {
            label: "None",
            disabled: !code.key,
            run: () => void run({ op: "setKey", id: code.id, key: null }),
          },
        ],
      },
      null,
      { label: "Merge into…", run: () => show({ type: "merge", ids: [code.id] }) },
      { label: "Split…", disabled: !n, run: () => show({ type: "split", id: code.id }) },
      {
        label: "Sort codes inside by name",
        disabled: !p.codes.some((c) => c.parentId === code.id),
        run: () => void run({ op: "sortCodes", parentId: code.id }, "Sorted by name."),
      },
      {
        label: "Save quotes as a document…",
        disabled: !n,
        run: () =>
          void saveReport(
            { kind: "quotes", query: { ...emptyQuery, any: [code.id] } },
            `${code.name} quotes`,
          ),
      },
      null,
      {
        label: "Remove",
        keys: "Del",
        danger: true,
        run: () => remove(p.codes, [code.id]),
      },
    ];
  };
}
function remove(codes: Code[], ids: string[]) {
  const all = new Set(ids.flatMap((i) => [...under(codes, i)]));
  void run(
    { op: "deleteCodes", ids },
    all.size > 1 ? `${all.size} codes and their codings removed.` : "Code and its codings removed.",
  );
  if (all.has(ui().codeId ?? "")) set({ codeId: null });
}

function Rename({ code, done }: { code: Code; done: () => void }) {
  const [text, setText] = useState(code.name);
  const over = useRef(false);
  const end = (save: boolean) => {
    if (over.current) return;
    over.current = true;
    if (save && text.trim() && text !== code.name) void editCode(code.id, { name: text });
    done();
  };
  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: opened by the user to type a name
      autoFocus
      aria-label="Name of the code"
      className="input h-6 flex-1"
      value={text}
      onFocus={(e) => e.target.select()}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => end(true)}
      onPointerDown={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") end(true);
        if (e.key === "Escape") end(false);
      }}
    />
  );
}

export function CodeTree() {
  const p = useProject();
  const { codeId, folded } = useUi();
  const [text, setText] = useState("");
  const [also, setAlso] = useState<string[]>([]);
  const [renaming, setRenaming] = useState<string | null>(null);
  const over = useDrag((s) => (s.over?.target === "code" ? s.over : null));
  const box = useRef<HTMLDivElement>(null);
  const menu = useCodeMenu();
  const nodes = useMemo<Node[]>(
    () =>
      text.trim()
        ? match(p.codes, text).map((code) => ({ code, depth: 0, children: [] }))
        : flat(tree(p.codes), new Set(folded)),
    [p.codes, text, folded],
  );
  const rows = useVirtualizer({
    count: nodes.length,
    getScrollElement: () => box.current,
    estimateSize: () => 28,
    overscan: 12,
    getItemKey: (i) => nodes[i]?.code.id ?? i,
  });
  const at = nodes.findIndex((n) => n.code.id === codeId);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only when another code is chosen
  useEffect(() => {
    if (at >= 0) rows.scrollToIndex(at, { align: "auto" });
  }, [codeId]);
  useEffect(() => {
    const on = (e: Event) => setRenaming((e as CustomEvent<string>).detail);
    window.addEventListener("rename-code", on);
    return () => window.removeEventListener("rename-code", on);
  }, []);
  const codes = useRef(p.codes);
  codes.current = p.codes;
  useEffect(
    () =>
      dropTarget("code", {
        accepts: (l, id) => {
          const c = codes.current.find((x) => x.id === id);
          return l.kind === "passage"
            ? !!c?.codable
            : l.kind === "code" && !under(codes.current, l.id).has(id);
        },
        between: (l) => l.kind === "code",
        drop: (l, id, half) => {
          if (l.kind === "passage") return void applyCodes(l.place, [id]);
          if (l.kind !== "code") return;
          const c = codes.current.find((x) => x.id === id);
          if (!c) return;
          const mates = codes.current.filter((x) => x.parentId === c.parentId && x.id !== l.id);
          const next = mates[mates.findIndex((x) => x.id === id) + 1]?.id ?? null;
          void run(
            {
              op: "moveCode",
              id: l.id,
              parentId: half === "into" ? id : c.parentId,
              before: half === "before" ? id : half === "after" ? next : null,
            },
            `“${l.label}” moved.`,
          );
        },
      }),
    [],
  );
  useEffect(
    () =>
      dropTarget("codes-end", {
        accepts: (l) => l.kind === "code",
        drop: (l) =>
          l.kind === "code" &&
          void run({ op: "moveCode", id: l.id, parentId: null, before: null }, `“${l.label}” moved.`),
      }),
    [],
  );
  const add = () => {
    const name = text.trim();
    void run({ op: "createCode", name: name || "New code", parentId: null, colour: null }).then((c) => {
      if (!c?.id) return;
      setText("");
      set({ codeId: c.id });
      if (!name) setTimeout(() => setRenaming(c.id), 60);
    });
  };
  const pick = (n: Node, e: { ctrlKey: boolean; metaKey: boolean }) => {
    if (mod(e) && codeId && codeId !== n.code.id)
      return setAlso(also.includes(n.code.id) ? also.filter((x) => x !== n.code.id) : [...also, n.code.id]);
    setAlso([]);
    set({ codeId: codeId === n.code.id && ui().view === "read" ? null : n.code.id });
  };
  const fold = (id: string) =>
    set((s) => ({ folded: s.folded.includes(id) ? s.folded.filter((f) => f !== id) : [...s.folded, id] }));
  const chosen = [...new Set([codeId, ...also].filter((x): x is string => !!x))];
  const key = (e: React.KeyboardEvent) => {
    const n = nodes[at];
    const to = (i: number) => nodes[i] && set({ codeId: (nodes[i] as Node).code.id });
    if (e.key === "ArrowDown" && !e.altKey) to(at + 1);
    else if (e.key === "ArrowUp" && !e.altKey) to(at < 0 ? nodes.length - 1 : at - 1);
    else if (e.key === "Home") to(0);
    else if (e.key === "End") to(nodes.length - 1);
    else if (!n) return;
    else if (e.altKey && e.key.startsWith("Arrow")) moveBy(p.codes, n.code, e.key);
    else if (e.key === "ArrowLeft") {
      if (n.children.length && !folded.includes(n.code.id)) fold(n.code.id);
      else if (n.code.parentId) set({ codeId: n.code.parentId });
    } else if (e.key === "ArrowRight" && folded.includes(n.code.id)) fold(n.code.id);
    else if (e.key === "F2") setRenaming(n.code.id);
    else if (isDelete(e)) remove(p.codes, chosen);
    else if (e.key === "Enter") {
      const place = ui().current;
      if (place && n.code.codable) void applyCodes(place, [n.code.id]);
      else quotes(n.code.id);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  return (
    <section aria-label="Codes" className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 items-center gap-1 px-2 py-1.5">
        <input
          className="input"
          aria-label="Find or add a code"
          placeholder="Find or add a code"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") setText("");
            if (e.key === "Enter" && text.trim()) {
              const n = nodes[0];
              if (n?.code.name.toLowerCase() === text.trim().toLowerCase()) set({ codeId: n.code.id });
              else add();
            }
          }}
        />
        <IconButton label={text.trim() ? `New code “${text.trim()}”` : "New code"} onClick={add}>
          <Plus size={15} />
        </IconButton>
      </div>
      {also.length > 0 && (
        <div className="flex shrink-0 items-center gap-2 border-y bg-press px-2 py-1">
          <span className="flex-1">{chosen.length} codes chosen</span>
          <button type="button" className="btn h-6" onClick={() => show({ type: "merge", ids: chosen })}>
            Merge…
          </button>
        </div>
      )}
      <div
        ref={box}
        role="tree"
        aria-label="Codes"
        tabIndex={0}
        aria-activedescendant={at >= 0 ? `code-${codeId}` : undefined}
        data-drop="codes-end"
        className="min-h-0 flex-1 overflow-auto px-1 pb-2 -outline-offset-2"
        onKeyDown={key}
      >
        {!p.codes.length && (
          <p className="px-2 py-2 text-pretty text-ink-2">
            No codes yet. Mark some words in a text and type a name, or add a code above.
          </p>
        )}
        {p.codes.length > 0 && !nodes.length && (
          <p className="px-2 py-2 text-ink-2">No code fits. Press Enter to add it.</p>
        )}
        <div className="relative" style={{ height: rows.getTotalSize() }}>
          {rows.getVirtualItems().map((v) => {
            const n = nodes[v.index] as Node;
            const c = n.code;
            const kids = !text.trim() && p.codes.some((x) => x.parentId === c.id);
            const here = over?.id === c.id ? over.half : null;
            return (
              <ContextMenu
                key={v.key}
                items={() => menu(c, () => setRenaming(c.id))}
                onContextMenu={() => !chosen.includes(c.id) && set({ codeId: c.id })}
                id={`code-${c.id}`}
                role="treeitem"
                aria-level={n.depth + 1}
                aria-expanded={kids ? !folded.includes(c.id) : undefined}
                aria-selected={chosen.includes(c.id)}
                aria-label={c.codable ? `${c.name}, ${plural(p.counts[c.id] ?? 0, "coding")}` : c.name}
                aria-keyshortcuts={c.key ?? undefined}
                data-drop="code"
                data-id={c.id}
                title={c.definition || undefined}
                className={cx(
                  "row absolute inset-x-0 gap-1.5 pr-2",
                  here === "into" && "outline-2 -outline-offset-2 outline-thread",
                  here === "before" &&
                    "before:absolute before:inset-x-0 before:-top-px before:h-[2px] before:bg-thread",
                  here === "after" &&
                    "after:absolute after:inset-x-0 after:-bottom-px after:h-[2px] after:bg-thread",
                )}
                style={{ transform: `translateY(${v.start}px)`, height: 28, paddingLeft: 2 + n.depth * 14 }}
                onPointerDown={(e) =>
                  renaming !== c.id && carry(e, { kind: "code", id: c.id, label: c.name, colour: c.colour })
                }
                onClick={(e) => pick(n, e)}
                onDoubleClick={() => {
                  const place = ui().current;
                  set({ codeId: c.id });
                  if (place && c.codable) void applyCodes(place, [c.id]);
                  else setRenaming(c.id);
                }}
              >
                {kids ? (
                  <button
                    type="button"
                    tabIndex={-1}
                    aria-label={folded.includes(c.id) ? "Unfold" : "Fold"}
                    className="grid size-4 shrink-0 place-items-center text-ink-2 hover:text-ink"
                    onPointerDown={(e) => e.stopPropagation()}
                    onClick={(e) => {
                      e.stopPropagation();
                      fold(c.id);
                    }}
                  >
                    {folded.includes(c.id) ? <CaretRight size={11} /> : <CaretDown size={11} />}
                  </button>
                ) : (
                  <span className="w-4 shrink-0" />
                )}
                <Thread colour={c.colour} hollow={!c.codable} />
                {renaming === c.id ? (
                  <Rename
                    code={c}
                    done={() => {
                      setRenaming(null);
                      box.current?.focus();
                    }}
                  />
                ) : (
                  <span className={cx("min-w-0 flex-1 truncate", !c.codable && "font-semibold")}>
                    {c.name}
                  </span>
                )}
                {c.key && (
                  <span
                    title={`Press ${c.key} to apply`}
                    className="shrink-0 rounded-[2px] border border-line-2 px-1 text-11 leading-[14px] text-ink-2"
                  >
                    {c.key}
                  </span>
                )}
                {c.codable && (
                  <span className="min-w-5 shrink-0 text-right text-12 text-ink-3">
                    {p.counts[c.id] ?? 0}
                  </span>
                )}
              </ContextMenu>
            );
          })}
        </div>
      </div>
    </section>
  );
}
