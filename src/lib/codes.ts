// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Code, CodeSet } from "./ipc";

export type Node = { code: Code; depth: number; children: Node[] };

/** A code whose parent is not in the list stands at the top, so no code is ever lost. */
export function tree(codes: Code[]): Node[] {
  const known = new Set(codes.map((c) => c.id));
  const by = new Map<string | null, Code[]>();
  for (const c of codes) {
    const at = c.parentId && known.has(c.parentId) ? c.parentId : null;
    const list = by.get(at);
    if (list) list.push(c);
    else by.set(at, [c]);
  }
  const grow = (parent: string | null, depth: number): Node[] =>
    (by.get(parent) ?? []).map((code) => ({ code, depth, children: grow(code.id, depth + 1) }));
  return grow(null, 0);
}

/** In reading order, without the children of folded codes. */
export function flat(nodes: Node[], folded: ReadonlySet<string> = new Set()): Node[] {
  return nodes.flatMap((n) => [n, ...(folded.has(n.code.id) ? [] : flat(n.children, folded))]);
}

export function under(codes: Code[], id: string): Set<string> {
  const out = new Set([id]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const c of codes)
      if (c.parentId && out.has(c.parentId) && !out.has(c.id)) {
        out.add(c.id);
        grew = true;
      }
  }
  return out;
}

export const pathOf = (codes: Code[], id: string) => {
  const parts: string[] = [];
  for (let c = codes.find((x) => x.id === id); c; c = codes.find((x) => x.id === c?.parentId))
    parts.unshift(c.name);
  return parts;
};

export type Lane = { code: Code; theme: number };
export type Loom = { lanes: Lane[]; themes: { name: string; id: string | null; from: number; to: number }[] };

/** One warp for each code in use, side by side with the others of its theme. */
export function lanes(codes: Code[], sets: CodeSet[], used: ReadonlySet<string>): Loom {
  const order = flat(tree(codes))
    .map((n) => n.code)
    .filter((c) => used.has(c.id));
  const themes = sets.filter((s) => s.kind === "theme");
  const home = (id: string) =>
    themes.findIndex((t) => t.members.some((m) => m.kind === "code" && m.id === id));
  const out: Loom = { lanes: [], themes: [] };
  [...themes.keys(), -1].forEach((t) => {
    const mine = order.filter((c) => home(c.id) === t);
    if (!mine.length) return;
    const from = out.lanes.length;
    for (const code of mine) out.lanes.push({ code, theme: out.themes.length });
    const set = themes[t];
    out.themes.push({
      name: set?.name ?? "Not in a theme",
      id: set?.id ?? null,
      from,
      to: out.lanes.length - 1,
    });
  });
  return out;
}

/** Codes whose name or path fits what was typed, best first. */
export function match(codes: Code[], typed: string): Code[] {
  const want = typed.trim().toLowerCase();
  const all = flat(tree(codes)).map((n) => n.code);
  if (!want) return all;
  const score = (c: Code) => {
    const n = c.name.toLowerCase();
    if (n === want) return 0;
    if (n.startsWith(want)) return 1;
    if (n.split(/[^\p{L}\p{N}]+/u).some((w) => w.startsWith(want))) return 2;
    if (n.includes(want)) return 3;
    if (want.split(/\s+/).every((w) => n.includes(w))) return 4;
    return 9;
  };
  return all
    .map((c, i) => ({ c, s: score(c), i }))
    .filter((x) => x.s < 9)
    .sort((a, b) => a.s - b.s || a.i - b.i)
    .map((x) => x.c);
}
