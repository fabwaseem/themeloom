// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/**
 * Dragging with the pointer. The browser's own drag and drop is taken by Windows as soon as
 * files can be dropped on the window, so items inside the window are carried by hand.
 */
import { create } from "zustand";
import type { Place } from "./ipc";

export type Load =
  | { kind: "code"; id: string; label: string; colour: string }
  | { kind: "passage"; place: Place; label: string }
  | { kind: "source"; id: string; label: string };
type Over = { target: string; id: string; half: "before" | "into" | "after" };
export const useDrag = create<{ load: Load | null; x: number; y: number; over: Over | null }>()(() => ({
  load: null,
  x: 0,
  y: 0,
  over: null,
}));

type Target = {
  accepts: (l: Load, id: string) => boolean;
  /** May a drop land before or after a row, and not only on it? */
  between?: (l: Load) => boolean;
  move?: (l: Load, x: number, y: number) => void;
  leave?: () => void;
  drop: (l: Load, id: string, half: Over["half"], x: number, y: number) => void;
};
const targets = new Map<string, Target>();
export function dropTarget(name: string, t: Target) {
  targets.set(name, t);
  return () => {
    if (targets.get(name) === t) targets.delete(name);
  };
}

function find(load: Load, x: number, y: number): Over | null {
  for (let el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-drop]"); el; ) {
    const [target = "", id = ""] = [el.dataset.drop, el.dataset.id];
    const t = targets.get(target);
    if (t?.accepts(load, id)) {
      const r = el.getBoundingClientRect();
      const k = (y - r.top) / r.height;
      const half = !t.between?.(load) ? "into" : k < 0.28 ? "before" : k > 0.72 ? "after" : "into";
      return { target, id, half };
    }
    el = el.parentElement?.closest<HTMLElement>("[data-drop]") ?? undefined;
  }
  return null;
}

/** Call from pointerdown. The drag starts after a few pixels, so clicks stay clicks. */
export function carry(e: { clientX: number; clientY: number; button: number }, load: Load, now = false) {
  if (e.button !== 0) return;
  const [x0, y0] = [e.clientX, e.clientY];
  let on = now;
  const stop = new AbortController();
  const leave = (o: Over | null) => o && targets.get(o.target)?.leave?.();
  const end = () => {
    stop.abort();
    leave(useDrag.getState().over);
    useDrag.setState({ load: null, over: null });
    document.body.style.cursor = "";
  };
  const move = (m: PointerEvent) => {
    if (!on && Math.hypot(m.clientX - x0, m.clientY - y0) < 5) return;
    if (!on) window.getSelection()?.removeAllRanges();
    on = true;
    document.body.style.cursor = "grabbing";
    const over = find(load, m.clientX, m.clientY);
    const old = useDrag.getState().over;
    if (old?.target !== over?.target) leave(old);
    if (over) targets.get(over.target)?.move?.(load, m.clientX, m.clientY);
    useDrag.setState({ load, x: m.clientX, y: m.clientY, over });
  };
  const opts = { signal: stop.signal, capture: true };
  window.addEventListener("pointermove", move, opts);
  window.addEventListener(
    "pointerup",
    (u) => {
      const over = on ? find(load, u.clientX, u.clientY) : null;
      const t = over && targets.get(over.target);
      if (on) window.addEventListener("click", (c) => c.stopPropagation(), { capture: true, once: true });
      if (on) setTimeout(() => window.dispatchEvent(new Event("drag-done")), 0);
      end();
      if (over && t) t.drop(load, over.id, over.half, u.clientX, u.clientY);
    },
    opts,
  );
  window.addEventListener("pointercancel", end, opts);
  window.addEventListener("keydown", (k) => k.key === "Escape" && (k.stopPropagation(), end()), opts);
}
