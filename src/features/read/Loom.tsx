// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Loom as Plan } from "@/lib/codes";
import { dyed, useDark } from "@/lib/dye";
import { set, useUi } from "@/lib/store";
import type { Passage } from "./passages";

/** Where a passage stands, in pixels from the top of the view. `line` is the height of its first line. */
export type Geometry = (selection: string) => { top: number; bottom: number; line: number } | null;

const LEAD = 30;
export const pitch = (n: number) => (n > 34 ? 7 : n > 22 ? 9 : 11);
export const loomWidth = (n: number) => (n ? LEAD + n * pitch(n) + 12 : 24);
const laneX = (i: number, n: number) => LEAD + (i + 0.5) * pitch(n);
const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

const ROW = 15;
/** The warps bend together above the text and are tied into their themes. */
export function LoomHead({ plan, right, width }: { plan: Plan; right: number; width: number }) {
  const dark = useDark();
  const codeId = useUi((s) => s.codeId);
  const n = plan.lanes.length;
  // A low window keeps its room for the text.
  const rows = Math.min(innerHeight >= 800 ? 5 : 3, plan.themes.length);
  const H = rows * ROW + 34;
  const left = width - right;
  // Each name ends at its own knot. Names climb like stairs, so neighbours do not touch.
  const knots = useMemo(() => {
    const x = plan.themes.map((t) => left + (laneX(t.from, n) + laneX(t.to, n)) / 2);
    return x.map((at, i) => ({
      x: at,
      row: rows - 1 - (i % rows),
      w: Math.min(at - (x[i - rows] ?? 0) - 14, 260),
    }));
  }, [plan, left, n, rows]);
  if (!n) return null;
  const tie = rows * ROW + 8;
  return (
    <div className="relative shrink-0 overflow-hidden border-b bg-sheet" style={{ height: H }}>
      <svg width={width} height={H} className="absolute inset-0" aria-hidden>
        {knots.map((k, i) => (
          <path
            key={plan.themes[i]?.id ?? "none"}
            d={`M${k.x} ${tie}V${k.row * ROW + 9}h-4`}
            stroke="var(--ink-3)"
            fill="none"
          />
        ))}
        {plan.lanes.map((l, i) => {
          const x = left + laneX(i, n);
          const t = plan.themes[l.theme] as Plan["themes"][0];
          const k = (knots[l.theme]?.x ?? x) + (i - (t.from + t.to) / 2) * 2;
          const on = !codeId || codeId === l.code.id;
          return (
            <path
              key={l.code.id}
              style={{
                d: `path("M${x} ${H}C${x} ${H - 14} ${k} ${tie + 16} ${k} ${tie}")`,
                transition: "d 200ms var(--out), stroke-opacity 150ms",
              }}
              fill="none"
              stroke={dyed(l.code.colour, dark)}
              strokeWidth={on ? 2 : 1.25}
              strokeOpacity={on ? 1 : 0.4}
            />
          );
        })}
        {knots.map((k, i) => {
          const t = plan.themes[i] as Plan["themes"][0];
          const w = (t.to - t.from) * 2 + 7;
          return t.id ? (
            <path
              key={t.id}
              d={`M${k.x - w / 2} ${tie + 1}h${w}M${k.x - w / 2} ${tie + 4}h${w}`}
              stroke="var(--ink)"
              strokeWidth={1.6}
            />
          ) : null;
        })}
      </svg>
      {knots.map((k, i) => {
        const t = plan.themes[i] as Plan["themes"][0];
        return (
          <span
            key={t.id ?? "none"}
            title={t.name}
            data-none={t.id ? undefined : ""}
            className="absolute truncate bg-sheet px-1 text-right font-serif text-[12.5px] text-ink-2 data-[none]:italic"
            style={{
              top: k.row * ROW + 2,
              height: ROW,
              lineHeight: `${ROW}px`,
              right: width - k.x + 4,
              maxWidth: k.w,
            }}
          >
            {t.name}
          </span>
        );
      })}
    </div>
  );
}

/** Woven margin: one warp for each code, dyed where the code applies. */
export function Loom({
  plan,
  passages,
  geometry,
  scroller,
  left,
  height,
  names,
}: {
  plan: Plan;
  passages: Passage[];
  geometry: Geometry;
  scroller: HTMLElement | null;
  left: number;
  height: number;
  names: Record<string, string>;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const dark = useDark();
  const selected = useUi((s) => s.selected);
  const codeId = useUi((s) => s.codeId);
  const [hover, setHover] = useState<{ id: string; code: string; who: string; y: number; x: number } | null>(
    null,
  );
  const width = loomWidth(plan.lanes.length);
  const hits = useRef<
    { x: number; y1: number; y2: number; sel: string; code: string; name: string; who: string }[]
  >([]);
  const born = useRef<Map<string, number> | null>(null);
  const lane = useMemo(() => new Map(plan.lanes.map((l, i) => [l.code.id, i])), [plan]);

  const draw = useCallback(() => {
    const el = canvas.current;
    const c = el?.getContext("2d");
    if (!el || !c || !height) return;
    const k = devicePixelRatio;
    if (el.width !== Math.round(width * k) || el.height !== Math.round(height * k)) {
      el.width = Math.round(width * k);
      el.height = Math.round(height * k);
    }
    c.setTransform(k, 0, 0, k, 0, 0);
    c.clearRect(0, 0, width, height);
    const n = plan.lanes.length;
    const css = getComputedStyle(document.documentElement);
    c.strokeStyle = css.getPropertyValue("--warp");
    c.lineWidth = 1;
    c.beginPath();
    for (let i = 0; i < n; i++) {
      const x = Math.round(laneX(i, n)) + 0.5;
      c.moveTo(x, 0);
      c.lineTo(x, height);
    }
    c.stroke();
    const now = performance.now();
    const first = !born.current;
    born.current ??= new Map();
    let moving = false;
    hits.current = [];
    const thick = pitch(n) > 8 ? 5 : 4;
    const twist = dark ? "rgb(0 0 0 / .3)" : "rgb(255 255 255 / .42)";
    type Weft = { y: number; i: number; colour: string; on: boolean; n: number };
    const wefts: Weft[] = [];
    passages.forEach((p, row) => {
      const g = geometry(p.sel.id);
      if (!g || g.bottom < -4 || g.top > height + 4) {
        if (first) for (const x of p.codes) born.current?.set(x.id, 0);
        return;
      }
      p.codes.forEach((x, m) => {
        const i = lane.get(x.code.id);
        if (i === undefined) return;
        const t0 = born.current?.get(x.id) ?? (first || calm() ? 0 : now);
        born.current?.set(x.id, t0);
        const grown = t0 ? Math.min(1, (now - t0) / 200) : 1;
        if (grown < 1) moving = true;
        const y1 = g.top + 3;
        const y2 = y1 + Math.max(6, g.bottom - g.top - 6) * (1 - (1 - grown) ** 3);
        const mates = p.codes.filter((o) => o.code.id === x.code.id);
        const share = mates.length > 1;
        const cx = laneX(i, n);
        const w = share ? thick / 2 - 0.25 : thick;
        const x0 = share ? cx - thick / 2 + mates.indexOf(x) * (w + 0.75) : cx - thick / 2;
        const on = p.sel.id === selected || (hover?.id === p.sel.id && hover.code === x.code.id);
        const dim = (codeId && codeId !== x.code.id) || (selected && p.sel.id !== selected && !codeId);
        const colour = dyed(x.code.colour, dark);
        c.globalAlpha = on ? 1 : dim ? 0.42 : 1;
        c.fillStyle = colour;
        c.fillRect(x0 - (on ? 0.75 : 0), y1, w + (on ? 1.5 : 0), y2 - y1);
        // The twist of the yarn.
        c.strokeStyle = twist;
        c.lineWidth = 1;
        c.beginPath();
        for (let y = Math.max(y1, -6) + 5; y < Math.min(y2, height + 6); y += 5) {
          c.moveTo(x0, y);
          c.lineTo(x0 + w, y - 2.5);
        }
        c.stroke();
        hits.current.push({
          x: cx,
          y1,
          y2,
          sel: p.sel.id,
          code: x.code.id,
          name: x.code.name,
          who: names[x.userId ?? ""] ?? "",
        });
        const step = Math.min(3, (g.line - 6) / Math.max(1, p.codes.length));
        wefts.push({ y: y1 + 5 + m * step, i, colour, on, n: row + m });
        if (on && g.bottom - g.top > g.line * 1.5)
          wefts.push({ y: y2 - 5 - m * step, i, colour, on, n: row + m + 1 });
      });
    });
    // Each weft runs from the text to its own warp, over one thread and under the next.
    for (const w of wefts) {
      c.globalAlpha = w.on ? 1 : 0.5;
      c.strokeStyle = w.colour;
      c.lineWidth = w.on ? 1.75 : 1;
      c.beginPath();
      let from = 2;
      for (let j = 0; j < w.i; j++) {
        if ((j + w.n) % 2) continue;
        const x = laneX(j, n);
        c.moveTo(from, w.y);
        c.lineTo(x - thick / 2 - 1.5, w.y);
        from = x + thick / 2 + 1.5;
      }
      c.moveTo(from, w.y);
      c.lineTo(laneX(w.i, n), w.y);
      c.stroke();
    }
    c.globalAlpha = 1;
    if (moving) requestAnimationFrame(() => latest.current());
  }, [plan, passages, geometry, width, height, dark, selected, codeId, hover, lane, names]);
  const latest = useRef(draw);
  latest.current = draw;
  useEffect(draw, [draw]);
  useEffect(() => {
    if (!scroller) return;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => latest.current());
    };
    const now = () => latest.current();
    scroller.addEventListener("scroll", now, { passive: true });
    scroller.addEventListener("loom", later);
    return () => {
      cancelAnimationFrame(frame);
      scroller.removeEventListener("scroll", now);
      scroller.removeEventListener("loom", later);
    };
  }, [scroller]);

  const at = (e: { clientX: number; clientY: number }) => {
    const r = canvas.current?.getBoundingClientRect();
    if (!r) return;
    const [x, y] = [e.clientX - r.left, e.clientY - r.top];
    return hits.current
      .filter((h) => Math.abs(h.x - x) <= pitch(plan.lanes.length) / 2 + 1 && y >= h.y1 - 2 && y <= h.y2 + 2)
      .sort((a, b) => a.y2 - a.y1 - (b.y2 - b.y1))[0];
  };
  return (
    <>
      <canvas
        ref={canvas}
        aria-hidden
        className="absolute top-0"
        style={{ left, width, height, cursor: hover ? "pointer" : undefined }}
        onPointerMove={(e) => {
          const h = at(e);
          if (h?.sel !== hover?.id || h?.code !== hover?.code || h)
            setHover(
              h
                ? { id: h.sel, code: h.code, who: h.who, y: e.nativeEvent.offsetY, x: e.nativeEvent.offsetX }
                : null,
            );
        }}
        onPointerLeave={() => setHover(null)}
        onClick={(e) => set({ selected: at(e)?.sel ?? null, inspector: true, drawer: true })}
        onWheel={(e) => scroller?.scrollBy(0, e.deltaY)}
      />
      {hover && (
        <div
          className="popup tip pointer-events-none absolute z-20 max-w-[220px] flex-col"
          style={{ top: Math.min(hover.y + 14, height - 50), right: `calc(100% - ${left + hover.x - 8}px)` }}
        >
          <span className="font-semibold">{hits.current.find((h) => h.code === hover.code)?.name}</span>
          <span className="text-ink-2">{hover.who}</span>
        </div>
      )}
    </>
  );
}
