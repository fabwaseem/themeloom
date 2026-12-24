// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Button, Fault, Spinner } from "@/components/ui";
import { trimmed, Units, whole } from "@/lib/anchor";
import { carry, dropTarget } from "@/lib/drag";
import { wash } from "@/lib/dye";
import { api, asError, type Place, pageUrl, type SourceView } from "@/lib/ipc";
import { set, ui, useUi } from "@/lib/store";
import type { Geometry } from "./Loom";
import type { Passage } from "./passages";
import { relink } from "./Sources";

type Frame = { x: number; y: number; w: number; h: number; turn: number };
type Rect = { l: number; t: number; r: number; b: number };
const GAP = 14;

/** Page points, which count from the bottom left, to fractions of the page as it is shown. */
function shown(f: Frame, x: number, y: number): [number, number] {
  const [a, b] = [x - f.x, y - f.y];
  const [u, v] =
    f.turn === 1 ? [b, a] : f.turn === 2 ? [f.w - a, b] : f.turn === 3 ? [f.w - b, f.h - a] : [a, f.h - b];
  return [u / f.w, v / f.h];
}
function points(f: Frame, u: number, v: number): [number, number] {
  const [a, b] = [u * f.w, v * f.h];
  const [x, y] =
    f.turn === 1 ? [b, a] : f.turn === 2 ? [f.w - a, b] : f.turn === 3 ? [f.h - b, f.w - a] : [a, f.h - b];
  return [x + f.x, y + f.y];
}
const box = (f: Frame, x1: number, y1: number, x2: number, y2: number): Rect => {
  const [a, b] = [shown(f, x1, y1), shown(f, x2, y2)];
  return {
    l: Math.min(a[0], b[0]),
    t: Math.min(a[1], b[1]),
    r: Math.max(a[0], b[0]),
    b: Math.max(a[1], b[1]),
  };
};

export function useLayout(id: string, rev: number) {
  return useQuery({
    queryKey: ["p", "layout", id, rev],
    queryFn: async () => {
      const n = new Float32Array(await api.pdfLayout(id));
      const count = n[0] ?? 0;
      const frames: Frame[] = [];
      for (let i = 0; i < count; i++) {
        const [x = 0, y = 0, w = 1, h = 1, turn = 0] = n.subarray(1 + i * 5, 6 + i * 5);
        frames.push({ x, y, w, h, turn });
      }
      return { frames, boxes: n.subarray(1 + count * 5) };
    },
  });
}

export function PdfView({
  data,
  passages,
  width,
  left,
  areas,
  onReady,
}: {
  data: SourceView;
  passages: Passage[];
  width: number;
  left: number;
  /** Dragging marks an area instead of words. */
  areas: boolean;
  onReady: (api: { geometry: Geometry; scroller: HTMLElement } | null) => void;
}) {
  const layout = useLayout(data.source.id, data.rev);
  const host = useRef<HTMLDivElement>(null);
  const { selected, codeId, current, jump } = useUi();
  const [seen, setSeen] = useState<[number, number]>([0, 2]);
  const [drawing, setDrawing] = useState<{ page: number; r: Rect } | null>(null);
  const text = data.text ?? "";
  const u = useMemo(() => new Units(text), [text]);
  const id = data.source.id;

  const tops = useMemo(() => {
    let y = GAP;
    const out = (layout.data?.frames ?? []).map((f) => {
      const t = y;
      y += (width * f.h) / f.w + GAP;
      return t;
    });
    return { at: out, total: y };
  }, [layout.data, width]);

  /** One rectangle for each line of a stretch of text, on each page. */
  const rects = useCallback(
    (start: number, end: number) => {
      const out: { page: number; r: Rect }[] = [];
      const d = layout.data;
      if (!d) return out;
      for (const p of data.pages) {
        const f = d.frames[p.page - 1];
        if (!f || p.end <= start || p.start >= end) continue;
        let last: Rect | null = null;
        for (let i = Math.max(start, p.start); i < Math.min(end, p.end); i++) {
          const [x1 = 0, y1 = 0, x2 = 0, y2 = 0] = d.boxes.subarray(i * 4, i * 4 + 4);
          if (x1 === x2 || y1 === y2) continue;
          const r = box(f, x1, y1, x2, y2);
          const mid = (r.t + r.b) / 2;
          if (last && mid > last.t && mid < last.b && r.l >= last.l - 0.01) {
            last.r = Math.max(last.r, r.r);
            last.t = Math.min(last.t, r.t);
            last.b = Math.max(last.b, r.b);
          } else {
            last = r;
            out.push({ page: p.page, r });
          }
        }
      }
      return out;
    },
    [layout.data, data.pages],
  );
  const drawn = useMemo(
    () =>
      passages.map((p) => {
        const t = p.sel;
        const f = layout.data?.frames[(t.page ?? 1) - 1];
        const list =
          t.x1 !== null && t.y1 !== null && t.x2 !== null && t.y2 !== null && f
            ? [{ page: t.page ?? 1, r: box(f, t.x1, t.y1, t.x2, t.y2) }]
            : t.start !== null && t.end !== null
              ? rects(t.start, t.end)
              : [];
        return { p, list, area: t.x1 !== null };
      }),
    [passages, rects, layout.data],
  );
  const high = useCallback(
    (page: number) => {
      const f = layout.data?.frames[page - 1];
      return f ? (width * f.h) / f.w : 0;
    },
    [layout.data, width],
  );

  const geometry = useCallback<Geometry>(
    (sel) => {
      const list = drawn.find((d) => d.p.sel.id === sel)?.list;
      const [a, b] = [list?.[0], list?.at(-1)];
      const y0 = host.current?.scrollTop ?? 0;
      if (!a || !b) return null;
      return {
        top: (tops.at[a.page - 1] ?? 0) + a.r.t * high(a.page) - y0 - 3,
        bottom: (tops.at[b.page - 1] ?? 0) + b.r.b * high(b.page) - y0 + 3,
        line: Math.max(14, (a.r.b - a.r.t) * high(a.page) + 6),
      };
    },
    [drawn, tops, high],
  );
  const live = useRef(geometry);
  live.current = geometry;
  const ready = !!layout.data;
  // biome-ignore lint/correctness/useExhaustiveDependencies: told once, `live` stays current
  useEffect(() => {
    if (!ready || !host.current) return;
    onReady({ geometry: (s) => live.current(s), scroller: host.current });
    host.current.scrollTop = Number(sessionStorage.getItem(`top:${id}`) ?? 0);
    return () => onReady(null);
  }, [ready, id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new geometry moves the threads
  useEffect(() => {
    host.current?.dispatchEvent(new Event("loom"));
  }, [geometry]);

  const look = useCallback(() => {
    const el = host.current;
    if (!el) return;
    sessionStorage.setItem(`top:${id}`, String(el.scrollTop));
    const a = tops.at.findLastIndex((t) => t <= el.scrollTop);
    const b = tops.at.findLastIndex((t) => t <= el.scrollTop + el.clientHeight);
    setSeen((s) => (s[0] === a && s[1] === b ? s : [a, b]));
  }, [tops, id]);
  useEffect(look, [look]);

  useEffect(() => {
    if (!jump || jump.sourceId !== id || !layout.data) return;
    const sel = jump.place?.id ? data.selections.find((s) => s.id === jump.place?.id) : jump.place;
    if (sel?.start !== null && sel?.start !== undefined && !jump.place?.id)
      set({ current: { sourceId: id, start: sel.start, end: sel.end ?? sel.start } });
    const target =
      sel?.x1 !== null && sel?.x1 !== undefined
        ? {
            page: sel.page ?? 1,
            r: box(
              layout.data.frames[(sel.page ?? 1) - 1] as Frame,
              sel.x1,
              sel.y1 ?? 0,
              sel.x2 ?? 0,
              sel.y2 ?? 0,
            ),
          }
        : sel?.start !== null && sel?.start !== undefined
          ? rects(sel.start, sel.end ?? sel.start + 1)[0]
          : undefined;
    if (target && host.current)
      host.current.scrollTop =
        (tops.at[target.page - 1] ?? 0) + target.r.t * high(target.page) - host.current.clientHeight / 3;
    set({ jump: null });
  }, [jump, id, layout.data, data.selections, rects, tops, high]);

  /** The character closest to a point on a page. */
  const near = (page: number, x: number, y: number) => {
    const p = data.pages.find((q) => q.page === page);
    const f = layout.data?.frames[page - 1];
    if (!p || !f || !layout.data) return null;
    let best = -1;
    let least = Number.POSITIVE_INFINITY;
    for (let i = p.start; i < p.end; i++) {
      const [x1 = 0, y1 = 0, x2 = 0, y2 = 0] = layout.data.boxes.subarray(i * 4, i * 4 + 4);
      if (x1 === x2) continue;
      const r = box(f, x1, y1, x2, y2);
      const dy = Math.max(r.t - y, 0, y - r.b) * (f.h / f.w) * 4;
      const dx = Math.max(r.l - x, 0, x - r.r);
      if (dx + dy < least) {
        least = dx + dy;
        best = x > (r.l + r.r) / 2 ? i + 1 : i;
      }
    }
    return best < 0 ? null : best;
  };
  const spot = (e: { clientX: number; clientY: number }) => {
    const el = host.current as HTMLDivElement;
    const y = e.clientY - el.getBoundingClientRect().top + el.scrollTop;
    const page = Math.max(1, tops.at.findLastIndex((t) => t <= y) + 1);
    const x = (e.clientX - el.getBoundingClientRect().left - left) / width;
    return { page, x, y: (y - (tops.at[page - 1] ?? 0)) / high(page) };
  };
  const over = (s: { page: number; x: number; y: number }) =>
    drawn
      .filter((d) =>
        d.list.some((a) => a.page === s.page && s.x >= a.r.l && s.x <= a.r.r && s.y >= a.r.t && s.y <= a.r.b),
      )
      .sort((a, b) => a.list.length - b.list.length);

  const down = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || e.nativeEvent.offsetX > e.currentTarget.clientWidth) return;
    const a = spot(e);
    if (a.x < -0.02 || a.x > 1.02) return;
    const el = e.currentTarget;
    const marked = ui().current;
    // Marked words can be carried to a code.
    if (
      marked &&
      marked.start != null &&
      rects(marked.start, marked.end ?? 0).some(
        (x) => x.page === a.page && a.x >= x.r.l && a.x <= x.r.r && a.y >= x.r.t && a.y <= x.r.b,
      )
    )
      return carry(e, {
        kind: "passage",
        place: marked,
        label: u.slice(marked.start, marked.end ?? 0).slice(0, 60),
      });
    el.focus({ preventScroll: true });
    const from = areas ? null : near(a.page, a.x, a.y);
    let place: Place | null = null;
    let moved = false;
    const f = layout.data?.frames[a.page - 1] as Frame;
    const move = (m: PointerEvent) => {
      const b = spot(m);
      if (!moved && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 4) return;
      moved = true;
      const edge = el.getBoundingClientRect();
      if (m.clientY > edge.bottom - 24) el.scrollTop += 14;
      if (m.clientY < edge.top + 24) el.scrollTop -= 14;
      if (areas) {
        const k = (v: number) => Math.min(1, Math.max(0, v));
        const y = b.page === a.page ? k(b.y) : b.page > a.page ? 1 : 0;
        const r = {
          l: Math.min(a.x, k(b.x)),
          r: Math.max(a.x, k(b.x)),
          t: Math.min(a.y, y),
          b: Math.max(a.y, y),
        };
        setDrawing({ page: a.page, r });
        const [p, q] = [points(f, r.l, r.t), points(f, r.r, r.b)];
        place = {
          sourceId: id,
          page: a.page,
          x1: Math.min(p[0], q[0]),
          y1: Math.min(p[1], q[1]),
          x2: Math.max(p[0], q[0]),
          y2: Math.max(p[1], q[1]),
        };
        return;
      }
      const to = near(b.page, b.x, b.y);
      if (from === null || to === null) return;
      const [p, q] = trimmed(
        text,
        ...whole(text, u.toUnit(Math.min(from, to)), u.toUnit(Math.max(from, to))),
      );
      place = p < q ? { sourceId: id, start: u.toPoint(p), end: u.toPoint(q) } : null;
      set({ current: place });
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      setDrawing(null);
      if (moved) return set({ current: place });
      const here = over(a);
      const i = here.findIndex((d) => d.p.sel.id === ui().selected);
      set({ current: null, selected: here.length ? (here[(i + 1) % here.length]?.p.sel.id ?? null) : null });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up, { once: true });
  };
  useEffect(
    () =>
      dropTarget("page", {
        accepts: (l) => l.kind === "code" && !!ui().current,
        drop: (l) => {
          const place = ui().current;
          if (l.kind === "code" && place)
            window.dispatchEvent(new CustomEvent("code-place", { detail: { place, id: l.id } }));
        },
      }),
    [],
  );

  if (layout.error)
    return (
      <div className="p-6">
        <Fault
          error={asError(layout.error)}
          action={<Button onClick={() => void relink(data.source)}>Find the file again…</Button>}
        />
      </div>
    );
  if (!layout.data)
    return (
      <div className="grid h-full place-items-center">
        <Spinner size={18} />
      </div>
    );
  const pct = (r: Rect, more = 0) => ({
    left: `calc(${r.l * 100}% - ${more}px)`,
    top: `calc(${r.t * 100}% - ${more}px)`,
    width: `calc(${(r.r - r.l) * 100}% + ${more * 2}px)`,
    height: `calc(${(r.b - r.t) * 100}% + ${more * 2}px)`,
  });
  const marked =
    drawing !== null
      ? []
      : current?.sourceId === id && current.start != null
        ? rects(current.start, current.end ?? 0)
        : current?.x1 != null && current.sourceId === id
          ? [
              {
                page: current.page ?? 1,
                r: box(
                  layout.data.frames[(current.page ?? 1) - 1] as Frame,
                  current.x1,
                  current.y1 ?? 0,
                  current.x2 ?? 0,
                  current.y2 ?? 0,
                ),
              },
            ]
          : [];
  return (
    <div
      ref={host}
      role="document"
      aria-label={`Pages of ${data.source.name}`}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the scroller takes the keyboard
      tabIndex={0}
      data-pane="page"
      data-drop="page"
      className="h-full overflow-y-scroll -outline-offset-2"
      onScroll={look}
      onPointerDown={down}
    >
      <div className="relative" style={{ height: tops.total }}>
        {layout.data.frames.map((f, i) => {
          if (i < seen[0] - 1 || i > seen[1] + 1) return null;
          return (
            <div
              // biome-ignore lint/suspicious/noArrayIndexKey: pages are known by their number
              key={i}
              data-page={i + 1}
              className="absolute bg-white shadow-[0_1px_3px_rgb(0_0_0/.3)]"
              style={{
                top: tops.at[i],
                left,
                width,
                height: (width * f.h) / f.w,
                cursor: areas ? "crosshair" : "text",
              }}
            >
              <img
                alt={`Page ${i + 1}`}
                draggable={false}
                className="absolute inset-0 size-full"
                src={pageUrl(id, i + 1, Math.min(2400, Math.ceil((width * devicePixelRatio) / 100) * 100))}
              />
              <div className="absolute inset-0 mix-blend-multiply">
                {drawn.flatMap(({ p, list, area }) =>
                  list
                    .filter((x) => x.page === i + 1)
                    .flatMap((x) =>
                      p.codes.map((c) => {
                        const on = p.sel.id === selected || c.code.id === codeId;
                        return (
                          <div
                            key={`${c.id}${x.r.t}${x.r.l}`}
                            className="absolute"
                            style={{
                              ...pct(x.r, 1),
                              background: wash(
                                c.code.colour,
                                false,
                                area ? 0.1 : on ? 0.4 : codeId ? 0.07 : 0.2,
                              ),
                              outline:
                                area || on
                                  ? `${on ? 2 : 1.5}px solid ${wash(c.code.colour, false, 0.95)}`
                                  : undefined,
                            }}
                          />
                        );
                      }),
                    ),
                )}
                {marked
                  .filter((x) => x.page === i + 1)
                  .map((x) => (
                    <div
                      key={`${x.r.l}${x.r.t}`}
                      className="absolute bg-[#b9b196]"
                      style={{ ...pct(x.r, 1), opacity: 0.75 }}
                    />
                  ))}
              </div>
              {drawing?.page === i + 1 && (
                <div className="absolute border-2 border-[#262522] border-dashed" style={pct(drawing.r)} />
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}
