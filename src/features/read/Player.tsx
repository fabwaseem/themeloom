// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ArrowClockwise, ArrowCounterClockwise, Pause, Play } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useRef, useState } from "react";
import { Button, cx, IconButton } from "@/components/ui";
import { refresh, run } from "@/lib/actions";
import type { Loom } from "@/lib/codes";
import { dyed, useDark } from "@/lib/dye";
import { clock } from "@/lib/format";
import { api, fileUrl, type SourceView } from "@/lib/ipc";
import { keysFor, LINUX, MAC } from "@/lib/platform";
import { set, useUi } from "@/lib/store";
import { seek, toggle, usePlayer } from "./clock";
import type { Passage } from "./passages";
import { relink } from "./Sources";

const RATES = [0.5, 0.75, 1, 1.25, 1.5, 2];

/** The recording with its wave. Drag over the wave to mark a stretch of time. */
/**
 * Where the player reads the recording. The Linux web engine cannot play from the app's own
 * address, so there the file is read into memory first.
 */
function useRecording(source: { id: string; file: string | null }, failed: (x: boolean) => void) {
  const url = fileUrl(source);
  const [held, setHeld] = useState<string>();
  useEffect(() => {
    if (!LINUX) return;
    let made: string | undefined;
    const stop = new AbortController();
    fetch(url, { signal: stop.signal })
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error(r.statusText))))
      .then((b) => {
        if (stop.signal.aborted) return;
        made = URL.createObjectURL(b);
        setHeld(made);
      })
      .catch(() => stop.signal.aborted || failed(true));
    return () => {
      stop.abort();
      if (made) URL.revokeObjectURL(made);
      setHeld(undefined);
    };
  }, [url, failed]);
  return LINUX ? held : url;
}

export function Player({ data, passages, plan }: { data: SourceView; passages: Passage[]; plan: Loom }) {
  const { source } = data;
  const { ms, playing } = usePlayer();
  const { current, selected, jump } = useUi();
  const [rate, setRate] = useState(1);
  const [broken, setBroken] = useState(false);
  const [tall, setTall] = useState(240);
  const [ready, setReady] = useState<HTMLMediaElement | null>(null);
  const el = useRef<HTMLVideoElement>(null);
  const src = useRecording(source, setBroken);
  const total = source.durationMs ?? 0;

  useEffect(() => {
    const m = el.current;
    setReady(m);
    usePlayer.setState({ el: m, sourceId: source.id, ms: 0, playing: false });
    let frame = 0;
    const tick = () => {
      if (m) usePlayer.setState({ ms: m.currentTime * 1000 });
      frame = requestAnimationFrame(tick);
    };
    const start = () => {
      usePlayer.setState({ playing: true });
      cancelAnimationFrame(frame);
      tick();
    };
    const stop = () => {
      cancelAnimationFrame(frame);
      usePlayer.setState({ playing: false, ms: (m?.currentTime ?? 0) * 1000 });
    };
    m?.addEventListener("play", start);
    m?.addEventListener("pause", stop);
    m?.addEventListener("ended", stop);
    return () => {
      cancelAnimationFrame(frame);
      m?.pause();
      m?.removeEventListener("play", start);
      m?.removeEventListener("pause", stop);
      m?.removeEventListener("ended", stop);
      usePlayer.setState({ el: null, sourceId: null, ms: 0, playing: false });
    };
  }, [source.id]);
  useEffect(() => {
    if (el.current) el.current.playbackRate = rate;
  }, [rate]);
  useEffect(() => {
    if (jump?.sourceId !== source.id || !ready) return;
    const s = data.selections.find((x) => x.id === jump.place?.id);
    if (s?.t1 != null) seek(s.t1);
    else if (s?.start != null) {
      const at = data.sync.filter((x) => x.pos <= (s.start as number)).at(-1);
      if (at) seek(at.ms);
    }
    if (data.text === null) set({ jump: null });
  }, [jump, source.id, data, ready]);

  const video = source.kind === "video";
  return (
    <div className="shrink-0 border-t bg-panel">
      {video && (
        <div
          role="separator"
          tabIndex={0}
          aria-valuenow={tall}
          aria-orientation="horizontal"
          aria-label="Height of the video"
          className="h-1.5 cursor-row-resize hover:bg-press"
          onKeyDown={(e) => {
            if (e.key === "ArrowUp") setTall((t) => Math.min(600, t + 20));
            if (e.key === "ArrowDown") setTall((t) => Math.max(90, t - 20));
          }}
          onPointerDown={(e) => {
            const [y, t] = [e.clientY, tall];
            const move = (m: PointerEvent) => setTall(Math.max(90, Math.min(600, t + y - m.clientY)));
            window.addEventListener("pointermove", move);
            window.addEventListener("pointerup", () => window.removeEventListener("pointermove", move), {
              once: true,
            });
          }}
        />
      )}
      <video
        ref={el}
        src={src}
        preload="metadata"
        className={video ? "mx-auto block bg-black" : "hidden"}
        style={{ height: `min(${tall}px, 40vh)`, maxWidth: "100%" }}
        onClick={toggle}
        onError={() => setBroken(true)}
        onLoadedMetadata={(e) => {
          const d = e.currentTarget.duration;
          e.currentTarget.playbackRate = rate;
          if (source.durationMs === null && Number.isFinite(d))
            void api.setDuration(source.id, Math.round(d * 1000)).then(refresh, () => {});
        }}
      >
        <track kind="captions" />
      </video>
      {broken ? (
        <div className="flex items-center gap-3 px-3 py-2">
          <p className="min-w-0 flex-1 text-pretty text-fault">
            This computer cannot play this file, or it is missing. Your transcript and codes are safe. If the
            file is there, convert it to MP3 or MP4.
          </p>
          <Button onClick={() => void relink(source)}>Find the file again…</Button>
        </div>
      ) : (
        <div className="flex items-center gap-1 px-2 py-1.5">
          <IconButton label="Back 5 seconds" keys="Ctrl+Left" onClick={() => seek(ms - 5000)}>
            <ArrowCounterClockwise size={16} />
          </IconButton>
          <IconButton label={playing ? "Pause" : "Play"} keys="Ctrl+Space" onClick={toggle}>
            {playing ? <Pause size={18} weight="fill" /> : <Play size={18} weight="fill" />}
          </IconButton>
          <IconButton label="Forward 5 seconds" keys="Ctrl+Right" onClick={() => seek(ms + 5000)}>
            <ArrowClockwise size={16} />
          </IconButton>
          <span className="w-[92px] text-center text-12 whitespace-nowrap">
            {clock(ms)} <span className="text-ink-3">/ {clock(total)}</span>
          </span>
          <Wave data={data} passages={passages} plan={plan} total={total} ms={ms} selected={selected} />
          <select
            className="input w-[68px] shrink-0"
            aria-label="Speed"
            value={rate}
            onChange={(e) => setRate(Number(e.target.value))}
          >
            {RATES.map((r) => (
              <option key={r} value={r}>
                {r}×
              </option>
            ))}
          </select>
          {data.text !== null && (
            <Button
              className="hidden min-[1240px]:inline-flex"
              title={`Marks the line of the cursor with the present time (${keysFor("Ctrl+J")})`}
              onClick={() => {
                const c = document.querySelector<HTMLElement>(".cm-content");
                c?.focus();
                c?.dispatchEvent(
                  new KeyboardEvent("keydown", {
                    key: "j",
                    ctrlKey: !MAC,
                    metaKey: MAC,
                    bubbles: true,
                    cancelable: true,
                  }),
                );
              }}
            >
              Mark time
            </Button>
          )}
          {data.sync.length > 0 && data.sync.some((s) => Math.abs(s.ms - ms) < 40) && !playing && (
            <Button
              look="plain"
              className="hidden min-[1240px]:inline-flex"
              onClick={() =>
                void run(
                  {
                    op: "removeSync",
                    ids: data.sync.filter((s) => Math.abs(s.ms - ms) < 40).map((s) => s.id),
                  },
                  "Time mark removed.",
                )
              }
            >
              Remove mark
            </Button>
          )}
          {current?.t1 != null && (
            <span className="sr-only">{`Marked ${clock(current.t1)} to ${clock(current.t2 ?? 0)}`}</span>
          )}
        </div>
      )}
    </div>
  );
}

function Wave({
  data,
  passages,
  plan,
  total,
  ms,
  selected,
}: {
  data: SourceView;
  passages: Passage[];
  plan: Loom;
  total: number;
  ms: number;
  selected: string | null;
}) {
  const id = data.source.id;
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [width, setWidth] = useState(0);
  const dark = useDark();
  const current = useUi((s) => s.current);
  const peaks = useQuery({
    queryKey: ["p", "peaks", id],
    queryFn: async () => new Uint8Array(await api.peaks(id)),
  });
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setWidth(el.clientWidth));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  /** Codings as times: marked on the wave, or through the transcript's time marks. */
  const spans = useMemo(() => {
    const time = (pos: number, end = false) => {
      const i = data.sync.findLastIndex((s) => s.pos <= pos);
      if (i < 0) return null;
      const [a, b] = [data.sync[i], data.sync[i + 1]];
      if (!a) return null;
      const len = (b?.pos ?? (data.text?.length || a.pos + 1)) - a.pos;
      return a.ms + ((b?.ms ?? total) - a.ms) * Math.min(1, len > 0 ? (pos - a.pos) / len : end ? 1 : 0);
    };
    const lane = new Map(plan.lanes.map((l, i) => [l.code.id, i]));
    return passages.flatMap(({ sel, codes }) => {
      const a = sel.t1 ?? (sel.start !== null ? time(sel.start) : null);
      const b = sel.t2 ?? (sel.end !== null ? time(sel.end, true) : null);
      if (a === null || b === null) return [];
      return codes.map((c) => ({
        key: c.id,
        id: sel.id,
        a,
        b,
        colour: c.code.colour,
        name: c.code.name,
        lane: lane.get(c.code.id) ?? 0,
      }));
    });
  }, [data, passages, plan, total]);
  const H = 34;
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new theme needs new colours
  useEffect(() => {
    const c = canvas.current?.getContext("2d");
    const el = canvas.current;
    if (!c || !el || !width) return;
    const k = devicePixelRatio;
    el.width = width * k;
    el.height = H * k;
    c.scale(k, k);
    c.fillStyle = getComputedStyle(el).color;
    const p = peaks.data;
    if (!p?.length) return c.fillRect(0, H / 2, width, 1);
    for (let x = 0; x < width; x += 2) {
      let top = 0;
      const [a, b] = [
        Math.floor((x / width) * p.length),
        Math.max(1, Math.ceil(((x + 2) / width) * p.length)),
      ];
      for (let i = a; i < b; i++) top = Math.max(top, p[i] ?? 0);
      const h = Math.max(1, (top / 255) * H);
      c.fillRect(x, (H - h) / 2, 1.25, h);
    }
  }, [peaks.data, width, dark]);
  const rows = Math.min(4, Math.max(1, plan.lanes.length));
  return (
    <div ref={box} className="relative min-w-0 flex-1" style={{ height: H + 6 + rows * 4 }}>
      <div
        role="slider"
        tabIndex={0}
        aria-label="Position in the recording"
        aria-valuemin={0}
        aria-valuemax={Math.round(total / 1000)}
        aria-valuenow={Math.round(ms / 1000)}
        aria-valuetext={clock(ms)}
        className="absolute inset-x-0 top-0 cursor-text rounded-[3px] bg-sheet text-ink-3"
        style={{ height: H }}
        onKeyDown={(e) => {
          const d = { ArrowLeft: -2000, ArrowRight: 2000, PageUp: 15000, PageDown: -15000 }[e.key];
          if (!d || e.ctrlKey || e.metaKey) return;
          e.preventDefault();
          seek(ms + d);
        }}
        onPointerDown={(e) => {
          if (e.button || !total) return;
          const r = e.currentTarget.getBoundingClientRect();
          const at = (x: number) => Math.round(Math.min(1, Math.max(0, (x - r.left) / r.width)) * total);
          const a = at(e.clientX);
          seek(a);
          set({ current: null });
          const move = (m: PointerEvent) => {
            if (Math.abs(m.clientX - e.clientX) < 4) return;
            const b = at(m.clientX);
            set({ current: { sourceId: id, t1: Math.min(a, b), t2: Math.max(a, b) }, selected: null });
          };
          window.addEventListener("pointermove", move);
          window.addEventListener("pointerup", () => window.removeEventListener("pointermove", move), {
            once: true,
          });
        }}
      >
        <canvas ref={canvas} className="pointer-events-none absolute inset-0 size-full" />
        {current?.sourceId === id && current.t1 != null && total > 0 && (
          <div
            className="absolute inset-y-0 border-thread border-x bg-select opacity-70"
            style={{
              left: `${(current.t1 / total) * 100}%`,
              width: `${(((current.t2 ?? 0) - current.t1) / total) * 100}%`,
            }}
          />
        )}
        <div
          className="pointer-events-none absolute inset-y-0 w-[2px] bg-thread"
          style={{ left: total ? `${Math.min(100, (ms / total) * 100)}%` : 0 }}
        />
      </div>
      {total > 0 &&
        spans.map((s) => (
          <button
            key={s.key}
            type="button"
            tabIndex={-1}
            title={s.name}
            aria-label={`${s.name} from ${clock(s.a)}`}
            className={cx("absolute h-[3px] min-w-[2px]", selected && selected !== s.id && "opacity-40")}
            style={{
              left: `${(s.a / total) * 100}%`,
              width: `${((s.b - s.a) / total) * 100}%`,
              top: H + 4 + (s.lane % rows) * 4,
              background: dyed(s.colour, dark),
            }}
            onClick={() => {
              set({ selected: s.id });
              seek(s.a);
            }}
          />
        ))}
    </div>
  );
}
