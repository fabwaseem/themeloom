// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { defaultKeymap } from "@codemirror/commands";
import {
  type ChangeSet,
  Compartment,
  EditorState,
  StateEffect,
  StateField,
  Transaction,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  lineNumbers,
  WidgetType,
} from "@codemirror/view";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { onFlush, run, useInfo } from "@/lib/actions";
import { trimmed, Units, whole } from "@/lib/anchor";
import { carry, dropTarget, useDrag } from "@/lib/drag";
import { useDark, wash } from "@/lib/dye";
import { clock } from "@/lib/format";
import type { Place, SourceView, Suggestion } from "@/lib/ipc";
import { mod } from "@/lib/platform";
import { set, ui, useUi } from "@/lib/store";
import { seek, usePlayer } from "./clock";
import type { Geometry } from "./Loom";
import type { Passage } from "./passages";

type Span = { id: string; from: number; to: number };
type Layer = { passages: Span[]; marks: Span[]; stamps: { id: string; from: number; ms: number }[] };
type Look = {
  tint: boolean;
  dark: boolean;
  selected: string | null;
  codeId: string | null;
  codes: Map<string, { id: string; colour: string }[]>;
};
type Extra = {
  said?: [number, number];
  found: [number, number][];
  at: number;
  offered: [number, number][];
  line?: number;
};

const setLayer = StateEffect.define<Layer>();
const setLook = StateEffect.define<Look>();
const setExtra = StateEffect.define<Partial<Extra>>();
const remote = Transaction.addToHistory.of(false);

class Stamp extends WidgetType {
  constructor(readonly ms: number) {
    super();
  }
  override eq(o: Stamp) {
    return o.ms === this.ms;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = "stamp";
    el.dataset.time = clock(this.ms);
    el.title = `Play from ${clock(this.ms)}`;
    el.onmousedown = (e) => {
      e.preventDefault();
      e.stopPropagation();
      seek(this.ms, true);
    };
    return el;
  }
  override ignoreEvent() {
    return true;
  }
}

type Coded = { layer: Layer; look: Look; deco: DecorationSet };
function decorate({ passages, marks, stamps }: Layer, k: Look): DecorationSet {
  const out = [];
  for (const m of marks)
    if (m.from < m.to) out.push(Decoration.mark({ class: `m-${m.id}` }).range(m.from, m.to));
  for (const s of stamps) out.push(Decoration.widget({ widget: new Stamp(s.ms), side: -1 }).range(s.from));
  for (const p of passages) {
    if (p.from >= p.to) continue;
    const on = p.id === k.selected;
    const codes = k.codes.get(p.id);
    if (codes && !codes.length)
      out.push(Decoration.mark({ class: on ? "noted said" : "noted" }).range(p.from, p.to));
    for (const c of codes ?? []) {
      const mine = k.codeId === c.id;
      const a = on ? 0.3 : mine ? 0.34 : k.codeId ? 0.05 : k.tint ? (k.dark ? 0.2 : 0.15) : 0;
      if (!a) continue;
      const edge = on ? `;box-shadow:inset 0 -2px ${wash(c.colour, k.dark, 0.9)}` : "";
      out.push(
        Decoration.mark({ attributes: { style: `background:${wash(c.colour, k.dark, a)}${edge}` } }).range(
          p.from,
          p.to,
        ),
      );
    }
  }
  return Decoration.set(out, true);
}
const coded = StateField.define<Coded>({
  create: () => ({
    layer: { passages: [], marks: [], stamps: [] },
    look: { tint: true, dark: false, selected: null, codeId: null, codes: new Map() },
    deco: Decoration.none,
  }),
  update(v, tr) {
    let { layer, look, deco } = v;
    let fresh = false;
    if (tr.docChanged) {
      // The same rule as in the database: typing at an edge stays outside.
      const move = (s: Span) => ({
        ...s,
        from: tr.changes.mapPos(s.from, 1),
        to: tr.changes.mapPos(s.to, -1),
      });
      layer = {
        passages: layer.passages.map(move),
        marks: layer.marks.map(move),
        stamps: layer.stamps.map((s) => ({ ...s, from: tr.changes.mapPos(s.from, 1) })),
      };
      deco = deco.map(tr.changes);
    }
    for (const e of tr.effects) {
      if (e.is(setLayer)) [layer, fresh] = [e.value, true];
      if (e.is(setLook)) [look, fresh] = [e.value, true];
    }
    if (fresh) deco = decorate(layer, look);
    return fresh || tr.docChanged ? { layer, look, deco } : v;
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
});
const extra = StateField.define<{ x: Extra; deco: DecorationSet }>({
  create: () => ({ x: { found: [], at: -1, offered: [] }, deco: Decoration.none }),
  update(v, tr) {
    let x = v.x;
    for (const e of tr.effects) if (e.is(setExtra)) x = { ...x, ...e.value };
    if (x === v.x) return tr.docChanged ? { x, deco: v.deco.map(tr.changes) } : v;
    const n = tr.state.doc.length;
    const out = [];
    const mark = (r: [number, number], cls: string, style?: string) =>
      r[0] < r[1] &&
      r[1] <= n &&
      out.push(Decoration.mark({ class: cls, attributes: style ? { style } : undefined }).range(...r));
    if (x.said) mark(x.said, "said");
    for (const r of x.offered) mark(r, "offered");
    for (const [i, r] of x.found.entries()) mark(r, i === x.at ? "found" : "", "background:var(--select)");
    if (x.line !== undefined && x.line <= n)
      out.push(
        Decoration.line({ attributes: { style: "background:var(--press)" } }).range(
          tr.state.doc.lineAt(x.line).from,
        ),
      );
    return { x, deco: Decoration.set(out, true) };
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
});

export type TextApi = { geometry: Geometry; scroller: HTMLElement; view: EditorView };

/** The place that is marked now, tidied at both ends. */
export function placeOf(v: EditorView, sourceId: string): Place | null {
  const { from, to } = v.state.selection.main;
  const text = v.state.doc.toString();
  const [a, b] = trimmed(text, ...whole(text, from, to));
  if (a >= b) return null;
  const u = new Units(text);
  return { sourceId, start: u.toPoint(a), end: u.toPoint(b) };
}
const under = (v: EditorView, pos: number) => {
  const { lineHeight } = getComputedStyle(v.contentDOM);
  const r = v.coordsAtPos(pos, -1) ?? v.dom.getBoundingClientRect();
  return { x: r.left, y: r.bottom + Number.parseFloat(lineHeight) * 0.1 };
};

export function TextView({
  data,
  passages,
  editing,
  finding,
  offered,
  onReady,
}: {
  data: SourceView;
  passages: Passage[];
  editing: boolean;
  finding: string | null;
  offered: Suggestion[];
  onReady: (api: TextApi | null) => void;
}) {
  const host = useRef<HTMLDivElement>(null);
  const [view, setView] = useState<EditorView | null>(null);
  const { settings } = useInfo();
  const dark = useDark();
  const selected = useUi((s) => s.selected);
  const codeId = useUi((s) => s.codeId);
  const jumping = useUi((s) => s.jump);
  const id = data.source.id;
  const base = useRef({ text: data.text ?? "", rev: data.rev });
  const pending = useRef<ChangeSet | null>(null);
  const saving = useRef<Promise<unknown> | null>(null);
  const timer = useRef(0);
  const box = useMemo(() => ({ edit: new Compartment(), numbers: new Compartment() }), []);
  const passagesNow = useRef(passages);
  passagesNow.current = passages;

  const flush = useCallback(async () => {
    clearTimeout(timer.current);
    await saving.current;
    const c = pending.current;
    if (!c || c.empty) return;
    const u = new Units(base.current.text);
    const changes: { from: number; to: number; insert: string }[] = [];
    c.iterChanges((from, to, _a, _b, text) =>
      changes.push({ from: u.toPoint(from), to: u.toPoint(to), insert: text.toString() }),
    );
    pending.current = null;
    base.current = {
      ...base.current,
      text: c.apply(EditorState.create({ doc: base.current.text }).doc).toString(),
    };
    saving.current = run({ op: "editText", sourceId: id, changes }).finally(() => {
      saving.current = null;
    });
    await saving.current;
  }, [id]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: one editor for each source
  useLayoutEffect(() => {
    if (!host.current) return;
    const kept = Number(localStorage.getItem(`at:${id}`) ?? 0);
    const mark = (v: EditorView) => {
      const current = placeOf(v, id);
      const old = ui().current;
      if (current?.start !== old?.start || current?.end !== old?.end) set({ current });
    };
    const v = new EditorView({
      parent: host.current,
      scrollTo: kept
        ? EditorView.scrollIntoView(Math.min(kept, data.text?.length ?? 0), { y: "start" })
        : undefined,
      state: EditorState.create({
        doc: data.text ?? "",
        extensions: [
          box.edit.of(EditorState.readOnly.of(true)),
          box.numbers.of([]),
          EditorView.lineWrapping,
          EditorState.allowMultipleSelections.of(false),
          EditorView.contentAttributes.of({
            "aria-label": `Text of ${data.source.name}`,
            spellcheck: "false",
            tabindex: "0",
            "data-drop": "text",
            "data-id": id,
          }),
          coded,
          extra,
          keymap.of(
            defaultKeymap.filter((k) => !["Mod-i", "Mod-Enter", "Alt-l", "Ctrl-l"].includes(k.key ?? "")),
          ),
          EditorView.updateListener.of((u) => {
            for (const tr of u.transactions)
              if (tr.docChanged && tr.annotation(Transaction.addToHistory) !== false) {
                pending.current = pending.current ? pending.current.compose(tr.changes) : tr.changes;
                clearTimeout(timer.current);
                timer.current = window.setTimeout(() => void flush(), 800);
              }
            if (u.geometryChanged || u.viewportChanged || u.docChanged)
              u.view.scrollDOM.dispatchEvent(new Event("loom"));
            if (u.selectionSet) mark(u.view);
          }),
          EditorView.domEventHandlers({
            dragstart: (e, w) => {
              e.preventDefault();
              const place = placeOf(w, id);
              const { from, to } = w.state.selection.main;
              if (place)
                carry(
                  e,
                  { kind: "passage", place, label: w.state.sliceDoc(from, Math.min(to, from + 60)) },
                  true,
                );
              return true;
            },
            drop: (e) => (e.preventDefault(), true),
            click: (e, w) => {
              if (!w.state.selection.main.empty) return false;
              const at = w.posAtCoords({ x: e.clientX, y: e.clientY });
              if (at === null) return false;
              const here = w.state
                .field(coded)
                .layer.passages.filter(
                  (s) => s.from <= at && at < s.to && passagesNow.current.some((p) => p.sel.id === s.id),
                )
                .sort((a, b) => a.to - a.from - (b.to - b.from));
              // A second click goes on to the next passage below the pointer.
              const i = here.findIndex((s) => s.id === ui().selected);
              set({ selected: here.length ? (here[(i + 1) % here.length] as Span).id : null });
              return false;
            },
            keydown: (e, w) => {
              if (e.isComposing || e.altKey) return false;
              const place = placeOf(w, id);
              if (mod(e) && e.key.toLowerCase() === "j" && usePlayer.getState().sourceId === id) {
                const u = new Units(w.state.doc.toString());
                const line = w.state.doc.lineAt(w.state.selection.main.head);
                const ms = Math.round(usePlayer.getState().ms);
                e.preventDefault();
                void run(
                  { op: "addSync", sourceId: id, pos: u.toPoint(line.from), ms },
                  `Marked ${clock(ms)} here.`,
                );
                return true;
              }
              if (e.ctrlKey || e.metaKey || !place || !w.state.readOnly) return false;
              if (/^[1-9]$/.test(e.key)) {
                window.dispatchEvent(new CustomEvent("code-key", { detail: e.key }));
                e.preventDefault();
                return true;
              }
              if (e.key === "Enter" || (e.key.length === 1 && e.key !== " ")) {
                e.preventDefault();
                set({
                  picking: {
                    place,
                    at: under(w, w.state.selection.main.to),
                    typed: e.key === "Enter" ? "" : e.key,
                  },
                });
                return true;
              }
              return false;
            },
          }),
        ],
      }),
    });
    setView(v);
    const layer = () => v.state.field(coded).layer.passages;
    const geometry: Geometry = (sel) => {
      const s = layer().find((x) => x.id === sel);
      if (!s || s.from >= s.to) return null;
      const top = v.scrollDOM.getBoundingClientRect().top;
      const [a, b] = [v.lineBlockAt(s.from), v.lineBlockAt(s.to)];
      const y0 = v.documentTop - top;
      const h = v.defaultLineHeight;
      if (y0 + b.bottom < -20 || y0 + a.top > v.scrollDOM.clientHeight + 20)
        return { top: y0 + a.top, bottom: y0 + b.bottom, line: h };
      const seen = (p: number) => p >= v.viewport.from && p <= v.viewport.to;
      const c = seen(s.from) ? v.coordsAtPos(s.from, 1) : null;
      const d = seen(s.to) ? v.coordsAtPos(s.to, -1) : null;
      return { top: c ? c.top - top : y0 + a.top, bottom: d ? d.bottom - top : y0 + b.bottom, line: h };
    };
    onReady({ geometry, scroller: v.scrollDOM, view: v });
    onFlush(flush);
    const save = () =>
      localStorage.setItem(`at:${id}`, String(v.lineBlockAtHeight(v.scrollDOM.scrollTop).from));
    window.addEventListener("beforeunload", save);
    let t = 0;
    const scrolled = () => {
      clearTimeout(t);
      t = window.setTimeout(save, 300);
    };
    v.scrollDOM.addEventListener("scroll", scrolled, { passive: true });
    return () => {
      clearTimeout(t);
      window.removeEventListener("beforeunload", save);
      void flush();
      onFlush(null);
      onReady(null);
      v.destroy();
    };
  }, [id]);

  // What Rust says is the truth, except while newer typing waits here.
  useEffect(() => {
    if (!view || pending.current || saving.current) return;
    const text = data.text ?? "";
    const old = view.state.doc.toString();
    const u = new Units(text);
    base.current = { text, rev: data.rev };
    let changes: { from: number; to: number; insert: string } | undefined;
    if (old !== text) {
      let a = 0;
      while (a < old.length && a < text.length && old[a] === text[a]) a++;
      let z = 0;
      while (
        z < old.length - a &&
        z < text.length - a &&
        old[old.length - 1 - z] === text[text.length - 1 - z]
      )
        z++;
      changes = { from: a, to: old.length - z, insert: text.slice(a, text.length - z) };
    }
    view.dispatch({
      changes,
      annotations: remote,
      effects: setLayer.of({
        passages: data.selections.flatMap((s) =>
          s.start === null || s.end === null
            ? []
            : [{ id: s.id, from: u.toUnit(s.start), to: u.toUnit(s.end) }],
        ),
        marks: data.marks.map((m) => ({ id: m.kind, from: u.toUnit(m.start), to: u.toUnit(m.end) })),
        stamps: data.sync
          .filter((s, i, all) => i === 0 || all[i - 1]?.pos !== s.pos)
          .map((s) => ({ id: s.id, from: u.toUnit(s.pos), ms: s.ms })),
      }),
    });
  }, [view, data]);

  useEffect(() => {
    view?.dispatch({
      effects: setLook.of({
        tint: settings.tint,
        dark,
        selected,
        codeId,
        codes: new Map(
          passages.map((p) => [p.sel.id, p.codes.map((c) => ({ id: c.code.id, colour: c.code.colour }))]),
        ),
      }),
    });
  }, [view, passages, settings.tint, dark, selected, codeId]);

  useEffect(() => {
    view?.dispatch({ effects: box.edit.reconfigure(EditorState.readOnly.of(!editing)) });
    if (editing) view?.focus();
    else void flush();
  }, [view, editing, box, flush]);
  useEffect(() => {
    view?.dispatch({ effects: box.numbers.reconfigure(settings.lineNumbers ? lineNumbers() : []) });
  }, [view, settings.lineNumbers, box]);

  useEffect(() => {
    const u = new Units(data.text ?? "");
    view?.dispatch({
      effects: setExtra.of({ offered: offered.map((s) => [u.toUnit(s.start), u.toUnit(s.end)]) }),
    });
  }, [view, offered, data.text]);

  // Go where another view pointed.
  useEffect(() => {
    if (!view || !jumping || jumping.sourceId !== id) return;
    const place = jumping.place;
    const sel = place?.id ? data.selections.find((s) => s.id === place.id) : undefined;
    const from = sel?.start ?? place?.start;
    if (from !== null && from !== undefined) {
      const u = new Units(view.state.doc.toString());
      const a = u.toUnit(from);
      const b = u.toUnit(sel?.end ?? place?.end ?? from);
      view.dispatch({
        selection: { anchor: sel ? a : b, head: a },
        effects: EditorView.scrollIntoView(a, { y: "center" }),
      });
      if (sel) set({ current: null });
      view.focus();
    }
    set({ jump: null });
  }, [view, jumping, id, data.selections]);

  // Dropping a code: on the marked words, or on the paragraph below the pointer.
  useEffect(() => {
    if (!view) return;
    const line = (x: number, y: number) => view.state.doc.lineAt(view.posAtCoords({ x, y }, false));
    return dropTarget("text", {
      accepts: (l) => l.kind === "code",
      move: (_, x, y) => {
        const l = placeOf(view, id) ? undefined : line(x, y).from;
        if (view.state.field(extra).x.line !== l) view.dispatch({ effects: setExtra.of({ line: l }) });
      },
      leave: () => view.dispatch({ effects: setExtra.of({ line: undefined }) }),
      drop: (l, _i, _h, x, y) => {
        view.dispatch({ effects: setExtra.of({ line: undefined }) });
        if (l.kind !== "code") return;
        let place = placeOf(view, id);
        if (!place) {
          const at = line(x, y);
          const text = view.state.doc.toString();
          const [a, b] = trimmed(text, at.from, at.to);
          const u = new Units(text);
          if (a < b) place = { sourceId: id, start: u.toPoint(a), end: u.toPoint(b) };
        }
        if (place) window.dispatchEvent(new CustomEvent("code-place", { detail: { place, id: l.id } }));
      },
    });
  }, [view, id]);

  // The words being spoken.
  const ms = usePlayer((s) => (s.sourceId === id ? s.ms : -1));
  const playing = usePlayer((s) => s.playing);
  const said = useMemo(() => {
    if (ms < 0) return -1;
    let at = -1;
    data.sync.forEach((s, i) => {
      if (s.ms <= ms + 20) at = i;
    });
    return at;
  }, [ms, data.sync]);
  useEffect(() => {
    if (!view) return;
    const [a, b] = [data.sync[said], data.sync[said + 1]];
    const u = new Units(data.text ?? "");
    const range: [number, number] | undefined = a
      ? [u.toUnit(a.pos), b ? u.toUnit(b.pos) : view.state.doc.length]
      : undefined;
    view.dispatch({
      effects: [
        setExtra.of({ said: range }),
        ...(playing && range ? [EditorView.scrollIntoView(range[0], { y: "nearest", yMargin: 90 })] : []),
      ],
    });
  }, [view, said, playing, data.sync, data.text]);

  // Find in this text.
  const [at, setAt] = useState(0);
  const places = useMemo(() => {
    const want = finding?.trim().toLowerCase();
    const text = (data.text ?? "").toLowerCase();
    const out: [number, number][] = [];
    // A few letters change length in lower case. The original text is used when that happens.
    const hay = text.length === data.text?.length ? text : (data.text ?? "");
    if (want)
      for (let i = hay.indexOf(want); i >= 0 && out.length < 5000; i = hay.indexOf(want, i + want.length))
        out.push([i, i + want.length]);
    return out;
  }, [finding, data.text]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new search starts at its first hit
  useEffect(() => setAt(0), [places]);
  useEffect(() => {
    if (!view) return;
    const p = places[at];
    view.dispatch({
      effects: [
        setExtra.of({ found: places, at }),
        ...(p ? [EditorView.scrollIntoView(p[0], { y: "center" })] : []),
      ],
    });
    window.dispatchEvent(new CustomEvent("found", { detail: { at, total: places.length } }));
  }, [view, places, at]);
  useEffect(() => {
    const go = (e: Event) =>
      setAt((i) =>
        places.length ? (i + (e as CustomEvent<number>).detail + places.length) % places.length : 0,
      );
    window.addEventListener("find-step", go);
    return () => window.removeEventListener("find-step", go);
  }, [places]);

  const dragging = useDrag((s) => s.load?.kind === "code");
  return <div ref={host} className={dragging ? "h-full [&_.cm-content]:cursor-copy" : "h-full"} />;
}
