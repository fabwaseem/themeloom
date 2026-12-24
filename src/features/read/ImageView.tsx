// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Empty } from "@/components/ui";
import { dropTarget } from "@/lib/drag";
import { dyed, useDark, wash } from "@/lib/dye";
import { fileUrl, type Place, type SourceView } from "@/lib/ipc";
import { set, ui, useUi } from "@/lib/store";
import type { Geometry } from "./Loom";
import type { Passage } from "./passages";
import { relink } from "./Sources";

export function ImageView({
  data,
  passages,
  width,
  left,
  zoom,
  onReady,
}: {
  data: SourceView;
  passages: Passage[];
  width: number;
  left: number;
  zoom: number;
  onReady: (api: { geometry: Geometry; scroller: HTMLElement } | null) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const dark = useDark();
  const { selected, codeId, current, jump } = useUi();
  const [broken, setBroken] = useState(false);
  const { id, width: W, height: H, name } = data.source;
  const w = Math.max(1, W ?? 1);
  const h = Math.max(1, H ?? 1);
  const k = (width / w) * zoom;
  const live = useRef<Geometry>(() => null);
  live.current = useCallback<Geometry>(
    (sel) => {
      const s = passages.find((p) => p.sel.id === sel)?.sel;
      if (!s || s.y1 === null || s.y2 === null) return null;
      const y = 20 - (host.current?.scrollTop ?? 0);
      return { top: y + Math.min(s.y1, s.y2) * k, bottom: y + Math.max(s.y1, s.y2) * k, line: 24 };
    },
    [passages, k],
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: told once for each picture
  useEffect(() => {
    if (host.current) onReady({ geometry: (s) => live.current(s), scroller: host.current });
    return () => onReady(null);
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the threads follow the zoom
  useEffect(() => {
    host.current?.dispatchEvent(new Event("loom"));
  }, [k, passages]);
  useEffect(() => {
    if (jump?.sourceId !== id) return;
    const s = data.selections.find((x) => x.id === jump.place?.id);
    if (s?.y1 != null && host.current) host.current.scrollTop = s.y1 * k - 80;
    set({ jump: null });
  }, [jump, id, data.selections, k]);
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
  if (broken || !W || !H)
    return (
      <div className="flex h-full bg-sheet">
        <Empty
          title="This picture cannot be shown"
          text="Its file is missing or damaged. Your codes are safe."
        >
          <Button look="main" onClick={() => void relink(data.source)}>
            Find the file again…
          </Button>
        </Empty>
      </div>
    );
  const rect = (s: Partial<Place>) => ({
    left: Math.min(s.x1 ?? 0, s.x2 ?? 0) * k,
    top: Math.min(s.y1 ?? 0, s.y2 ?? 0) * k,
    width: Math.abs((s.x2 ?? 0) - (s.x1 ?? 0)) * k,
    height: Math.abs((s.y2 ?? 0) - (s.y1 ?? 0)) * k,
  });
  const down = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    host.current?.focus({ preventScroll: true });
    const o = e.currentTarget.getBoundingClientRect();
    const at = (m: { clientX: number; clientY: number }) => [
      Math.round(Math.min(w, Math.max(0, (m.clientX - o.left) / k))),
      Math.round(Math.min(h, Math.max(0, (m.clientY - o.top) / k))),
    ];
    const [x, y] = at(e) as [number, number];
    let place: Place | null = null;
    const move = (m: PointerEvent) => {
      const [x2, y2] = at(m) as [number, number];
      if (!place && Math.hypot(m.clientX - e.clientX, m.clientY - e.clientY) < 5) return;
      place = {
        sourceId: id,
        x1: Math.min(x, x2),
        y1: Math.min(y, y2),
        x2: Math.max(x, x2),
        y2: Math.max(y, y2),
      };
      set({ current: place, selected: null });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener(
      "pointerup",
      () => {
        window.removeEventListener("pointermove", move);
        if (place) return;
        const here = passages
          .map((p) => p.sel)
          .filter(
            (s) =>
              s.x1 !== null && x >= (s.x1 ?? 0) && x <= (s.x2 ?? 0) && y >= (s.y1 ?? 0) && y <= (s.y2 ?? 0),
          );
        const i = here.findIndex((s) => s.id === ui().selected);
        set({ current: null, selected: here.length ? (here[(i + 1) % here.length]?.id ?? null) : null });
      },
      { once: true },
    );
  };
  return (
    <div
      ref={host}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: the scroller takes the keyboard
      tabIndex={0}
      data-pane="page"
      data-drop="page"
      className="h-full overflow-auto -outline-offset-2"
    >
      <div
        className="relative my-5 cursor-crosshair touch-none shadow-[0_1px_3px_rgb(0_0_0/.3)]"
        style={{ marginLeft: left, width: w * k, height: h * k }}
        onPointerDown={down}
      >
        <img
          alt={name}
          draggable={false}
          src={fileUrl(data.source)}
          className="size-full"
          onError={() => setBroken(true)}
        />
        {passages.map(({ sel, codes }) => {
          if (sel.x1 === null) return null;
          const c = codes[0]?.code;
          if (!c) return null;
          const on = sel.id === selected || codes.some((x) => x.code.id === codeId);
          return (
            <div
              key={sel.id}
              title={codes.map((x) => x.code.name).join(", ")}
              className="absolute rounded-[2px]"
              style={{
                ...rect(sel),
                border: `${on ? 3 : 2}px solid ${dyed(c.colour, false)}`,
                background: wash(c.colour, dark, on ? 0.2 : 0.07),
              }}
            />
          );
        })}
        {current?.sourceId === id && current.x1 != null && (
          <div
            className="absolute border-2 border-[#262522] border-dashed bg-[#26252218]"
            style={rect(current)}
          />
        )}
      </div>
    </div>
  );
}
