// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useMemo } from "react";
import { lanes } from "@/lib/codes";
import type { Code, ProjectView, Selection, SourceView } from "@/lib/ipc";

export type Coded = { id: string; code: Code; mine: boolean; userId: string | null; example: boolean };
export type Passage = { sel: Selection; codes: Coded[] };

/** The passages of a source with their codes, and the warps they need. */
export function usePassages(view: SourceView | undefined, p: ProjectView, who: string) {
  return useMemo(() => {
    const codes = new Map(p.codes.map((c) => [c.id, c]));
    const by = new Map<string, Coded[]>();
    const used = new Set<string>();
    for (const c of view?.codings ?? []) {
      const code = codes.get(c.codeId);
      if (!code || (who && c.userId !== who)) continue;
      used.add(code.id);
      const list = by.get(c.selectionId) ?? [];
      list.push({
        id: c.id,
        code,
        mine: c.userId === p.project.userId,
        userId: c.userId,
        example: c.example,
      });
      by.set(c.selectionId, list);
    }
    // Passages with only a memo or a comment are shown too, without a thread.
    const noted = new Set(
      p.memos.flatMap((m) => m.links.filter((l) => l.kind === "selection").map((l) => l.id)),
    );
    const passages: Passage[] = (view?.selections ?? []).flatMap((sel) => {
      const list = by.get(sel.id) ?? [];
      return list.length || noted.has(sel.id) || sel.comment ? [{ sel, codes: list }] : [];
    });
    return { passages, loom: lanes(p.codes, p.sets, used) };
  }, [view, p.codes, p.sets, p.memos, p.project.userId, who]);
}

/** The next passage in reading order. */
export function step(passages: Passage[], from: string | null, d: 1 | -1) {
  const key = (s: Selection) => [s.page ?? 0, s.start ?? s.t1 ?? s.y1 ?? -1, s.end ?? 0] as const;
  const order = passages
    .map((p) => p.sel)
    .sort((a, b) => {
      const [x, y] = [key(a), key(b)];
      return x[0] - y[0] || x[1] - y[1] || y[2] - x[2];
    });
  const i = order.findIndex((s) => s.id === from);
  return order[i < 0 ? (d > 0 ? 0 : order.length - 1) : (i + d + order.length) % order.length];
}
