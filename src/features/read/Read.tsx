// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  ArrowDown,
  ArrowUp,
  BoundingBox,
  DotsThree,
  MagnifyingGlass,
  NotePencil,
  PencilSimple,
  Printer,
  Quotes,
  SidebarSimple,
  Sparkle,
  X,
} from "@phosphor-icons/react";
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Button, Choice, cx, DropMenu, Empty, Fault, IconButton, Spinner, Splitter } from "@/components/ui";
import { addSources, applyCodes, history, run, settle, useInfo, useProject, useSource } from "@/lib/actions";
import { Units } from "@/lib/anchor";
import { clock, plural } from "@/lib/format";
import { asError, type Place, type Suggestion } from "@/lib/ipc";
import { isDelete, isMemo, isPlay, keysFor, mod } from "@/lib/platform";
import { say, set, show, ui, useUi } from "@/lib/store";
import { CodeTree } from "../codes/CodeTree";
import { inField, print } from "../shell/App";
import { seek, toggle, usePlayer } from "./clock";
import { ImageView } from "./ImageView";
import { Inspector, newMemo } from "./Inspector";
import { type Geometry, Loom, LoomHead, loomWidth } from "./Loom";
import { Paper } from "./Paper";
import { PdfView } from "./PdfView";
import { backToText, Picker } from "./Picker";
import { Player } from "./Player";
import { step, usePassages } from "./passages";
import { attach, Sources, useSourceMenu } from "./Sources";
import { Suggest } from "./Suggest";
import { TextView } from "./TextView";

const COLUMN = { narrow: 32, medium: 39, wide: 50 };

function Side() {
  const { panel, sourcesShare } = useUi();
  const box = useRef<HTMLDivElement>(null);
  if (panel < 0) return null;
  return (
    <>
      <div
        ref={box}
        className="flex shrink-0 flex-col bg-panel"
        style={{ width: Math.min(panel, innerWidth * 0.34) }}
      >
        <div className="flex min-h-0 flex-col" style={{ height: `${sourcesShare * 100}%` }}>
          <Sources />
        </div>
        <Splitter
          axis="y"
          label="Height of the source list"
          onMove={(d) => {
            const h = box.current?.clientHeight ?? 600;
            set((s) => ({ sourcesShare: Math.max(0.12, Math.min(0.8, s.sourcesShare + d / h)) }));
          }}
        />
        <CodeTree />
      </div>
      <Splitter
        axis="x"
        label="Width of the side panel"
        onMove={(d) => set((s) => ({ panel: Math.max(200, Math.min(460, s.panel + d)) }))}
      />
    </>
  );
}

function FindBar({
  value,
  onChange,
  onClose,
}: {
  value: string;
  onChange: (v: string) => void;
  onClose: () => void;
}) {
  const [found, setFound] = useState({ at: 0, total: 0 });
  useEffect(() => {
    const on = (e: Event) => setFound((e as CustomEvent).detail);
    window.addEventListener("found", on);
    return () => window.removeEventListener("found", on);
  }, []);
  const go = (d: number) => window.dispatchEvent(new CustomEvent("find-step", { detail: d }));
  return (
    <div className="flex h-9 shrink-0 items-center gap-1 border-b bg-panel px-2">
      <input
        // biome-ignore lint/a11y/noAutofocus: opened with Ctrl+F
        autoFocus
        className="input max-w-[320px]"
        aria-label="Find in this text"
        placeholder="Find in this text"
        value={value}
        onFocus={(e) => e.target.select()}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") go(e.shiftKey ? -1 : 1);
          if (e.key === "Escape") onClose();
        }}
      />
      <span className="min-w-[80px] px-1 text-12 text-ink-2" role="status">
        {value.trim() ? (found.total ? `${found.at + 1} of ${found.total}` : "Not found") : ""}
      </span>
      <IconButton label="Previous" keys="Shift+Enter" disabled={!found.total} onClick={() => go(-1)}>
        <ArrowUp size={14} />
      </IconButton>
      <IconButton label="Next" keys="Enter" disabled={!found.total} onClick={() => go(1)}>
        <ArrowDown size={14} />
      </IconButton>
      <Button
        look="plain"
        disabled={!value.trim()}
        onClick={() => set({ view: "analysis", tab: "find", findTerm: value.trim() })}
      >
        Search all texts
      </Button>
      <IconButton label="Close" className="ml-auto" onClick={onClose}>
        <X size={14} />
      </IconButton>
    </div>
  );
}

/** Says what can be done with the marked passage. It always has its own row. */
function PassageBar({
  words,
  vivo,
  memo,
  hint,
}: {
  words: string;
  vivo: () => void;
  memo: () => void;
  hint: string;
}) {
  const { current, who } = useUi();
  const p = useProject();
  if (!current)
    return (
      <div className="flex h-9 shrink-0 items-center gap-3 border-t bg-panel px-3 text-ink-2">
        <span className="truncate">{hint}</span>
        {p.users.length > 1 && (
          <select
            className="input ml-auto w-[170px] shrink-0"
            aria-label="Whose coding is shown"
            value={who}
            onChange={(e) => set({ who: e.target.value, selected: null })}
          >
            <option value="">Coding of everybody</option>
            {p.users.map((u) => (
              <option key={u.id} value={u.id}>
                Only {u.name}
              </option>
            ))}
          </select>
        )}
      </div>
    );
  const what =
    current.t1 != null
      ? `${clock(current.t1, true)} to ${clock(current.t2 ?? 0, true)}`
      : current.x1 != null
        ? "Area marked"
        : `${plural(words.split(/\s+/).filter(Boolean).length, "word")} marked`;
  return (
    <div className="flex h-9 shrink-0 items-center gap-1.5 border-t bg-panel px-3">
      <span className="mr-2 truncate">{what}</span>
      <Button
        onClick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          set({ picking: { place: current, at: { x: r.left, y: r.top - 4 }, typed: "" } });
        }}
      >
        Code…
      </Button>
      {current.start != null && (
        <Button disabled={words.length > 200} title={keysFor("Ctrl+I")} onClick={vivo}>
          <Quotes size={14} /> Use these words
        </Button>
      )}
      <Button title={keysFor("Ctrl+M")} onClick={memo}>
        <NotePencil size={14} /> Memo
      </Button>
    </div>
  );
}

/** Three columns leave the text too little room below this width. */
const small = matchMedia("(max-width: 1119px)");
const useNarrow = () =>
  useSyncExternalStore(
    (f) => {
      small.addEventListener("change", f);
      return () => small.removeEventListener("change", f);
    },
    () => small.matches,
  );

export default function Read() {
  const p = useProject();
  const { settings } = useInfo();
  const { sourceId, who, inspector, suggesting, inspectorWidth, selected, current, picking } = useUi();
  const narrow = useNarrow();
  const drawer = useUi((s) => s.drawer);
  const details = narrow ? drawer : inspector;
  const card = p.sources.find((s) => s.id === sourceId);
  const q = useSource(card?.id ?? null);
  const data = q.data;
  const { passages, loom } = usePassages(data, p, who);
  const [editing, setEditing] = useState(false);
  const [finding, setFinding] = useState<string | null>(null);
  const [pageMode, setPageMode] = useState<"page" | "text">("page");
  const [areas, setAreas] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [offered, setOffered] = useState<Suggestion[]>([]);
  const [api, setApi] = useState<{ geometry: Geometry; scroller: HTMLElement } | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  const pane = useRef<HTMLDivElement>(null);
  const menu = useSourceMenu();

  useEffect(() => {
    if (!card && p.sources[0]) set({ sourceId: p.sources[0].id });
  }, [card, p.sources]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another source starts clean
  useEffect(() => {
    setEditing(false);
    setFinding(null);
    setOffered([]);
    setZoom(1);
    set({ current: null });
  }, [card?.id]);
  const has = !!data;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the pane appears with the data
  useEffect(() => {
    const el = pane.current;
    if (!el) return;
    const read = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    read();
    const o = new ResizeObserver(read);
    o.observe(el);
    return () => o.disconnect();
  }, [has, card?.id]);

  const paged = data?.source.kind === "pdf" && pageMode === "page";
  const image = data?.source.kind === "image";
  const media = data?.source.kind === "audio" || data?.source.kind === "video";
  const text = !!data && data.text !== null && !paged && !image;
  const editable = text && data?.source.kind !== "pdf";

  const units = useRef(new Units(""));
  if (units.current.text !== (data?.text ?? "")) units.current = new Units(data?.text ?? "");
  const words =
    current?.start != null && current.end != null
      ? units.current.slice(current.start, current.end).replace(/\s+/g, " ")
      : "";
  const vivo = useCallback(() => {
    const place = ui().current;
    if (place?.start == null || place.end == null) return;
    const said = units.current.slice(place.start, place.end).replace(/\s+/g, " ");
    if (said.length > 200) return say("Mark fewer words. A code name can have 200 letters at most.");
    void applyCodes(place, [], `“${said}”`);
  }, []);
  const memo = useCallback(async () => {
    const { current: place, selected: sel } = ui();
    if (sel && !place) return newMemo([{ kind: "selection", id: sel }]);
    if (!place) return newMemo(sourceId ? [{ kind: "source", id: sourceId }] : []);
    await newMemo([], place);
  }, [sourceId]);

  useEffect(() => {
    const byKey = (key: string, place: Place | null) => {
      const c = p.codes.find((x) => x.key === key);
      if (!place) return;
      if (c) void applyCodes(place, [c.id]);
      else say(`No code uses the key ${key}. Give it one in the menu of a code.`);
    };
    const key = (e: Event) => byKey((e as CustomEvent<string>).detail, ui().current);
    const put = (e: Event) => {
      const d = (e as CustomEvent<{ place: Place; id: string }>).detail;
      void applyCodes(d.place, [d.id]);
    };
    const down = (e: KeyboardEvent) => {
      if (ui().dialog || ui().picking) return;
      const k = e.key.toLowerCase();
      const ctrl = mod(e) && !e.altKey;
      const act = (f: () => void) => {
        e.preventDefault();
        f();
      };
      if (ctrl && k === "f" && text) return act(() => setFinding((f) => f ?? ""));
      if (ctrl && k === "e" && !e.shiftKey && editable) return act(() => setEditing((x) => !x));
      if (isPlay(e) && usePlayer.getState().el) return act(toggle);
      if (inField(e.target)) return;
      if (ctrl && (k === "arrowleft" || k === "arrowright") && usePlayer.getState().el && !editing)
        return act(() => seek(usePlayer.getState().ms + (k === "arrowleft" ? -5000 : 5000)));
      if (ctrl && k === "i") return act(vivo);
      if (isMemo(e)) return act(() => void memo());
      if (e.key === "F8")
        return act(() => {
          const next = step(passages, ui().selected, e.shiftKey ? -1 : 1);
          if (next && sourceId)
            set({ selected: next.id, jump: { sourceId, place: { id: next.id }, n: Date.now() } });
        });
      if (editing) {
        if (e.key === "Escape") act(() => setEditing(false));
        return;
      }
      const tree = e.target instanceof HTMLElement && e.target.closest("[role=tree],[role=listbox]");
      if (isDelete(e) && !tree) {
        const codes = passages.find((x) => x.sel.id === ui().selected)?.codes;
        if (codes)
          act(
            () =>
              void run(
                { op: "removeCodings", ids: codes.map((c) => c.id) },
                "Codes removed from the passage.",
              ),
          );
      }
      if (e.key === "Escape") {
        if (ui().selected || ui().codeId || ui().current) {
          set({ selected: null, codeId: null, current: null });
          window.getSelection()?.collapseToEnd();
        }
      }
      // Pages and pictures have no text cursor, so typing is picked up here.
      const pageHas = e.target instanceof HTMLElement && e.target.closest("[data-pane=page]");
      const wave = ui().current?.t1 != null;
      const place = ui().current;
      if ((pageHas || wave) && !tree && place && !e.ctrlKey && !e.metaKey && !e.altKey) {
        if (/^[1-9]$/.test(e.key)) return act(() => byKey(e.key, place));
        if (e.key === "Enter" || (e.key.length === 1 && e.key !== " "))
          act(() => {
            const r = pane.current?.getBoundingClientRect();
            set({
              picking: {
                place,
                at: { x: (r?.left ?? 0) + (r?.width ?? 0) / 3, y: (r?.top ?? 0) + (r?.height ?? 0) / 3 },
                typed: e.key === "Enter" ? "" : e.key,
              },
            });
          });
      }
    };
    window.addEventListener("code-key", key);
    window.addEventListener("code-place", put);
    window.addEventListener("keydown", down);
    return () => {
      window.removeEventListener("code-key", key);
      window.removeEventListener("code-place", put);
      window.removeEventListener("keydown", down);
    };
  }, [p.codes, passages, text, editable, editing, sourceId, vivo, memo]);

  const names = useRef<Record<string, string>>({});
  if (p.users.some((u) => names.current[u.id] !== u.name))
    names.current = Object.fromEntries(p.users.map((u) => [u.id, u.name]));

  // The column, the margin and the space around them.
  const bar = 15;
  const lw = loomWidth(loom.lanes.length);
  const gutter = text ? 40 : 0;
  const want = paged || image ? 760 : COLUMN[settings.column] * settings.textSize * 0.98;
  const column = Math.max(220, Math.min(want, size.w - bar - lw - gutter - 28));
  const pad = Math.max(12, (size.w - bar - lw - gutter - column) / 2);
  const right = pad + gutter + column + 6;
  const showLoom = !!api && loom.lanes.length > 0;

  if (!p.sources.length)
    return (
      <>
        <Side />
        <div className="flex min-w-0 flex-1 bg-sheet">
          <Empty
            title="Add the first text"
            text="Drop files anywhere in this window. Themeloom reads Word, PDF, plain text, RTF, subtitles, pictures, sound and video."
          >
            <Button look="main" onClick={() => void addSources()}>
              Add files…
            </Button>
            <Button className="h-[30px]" onClick={() => show({ type: "newText" })}>
              Type or paste a text
            </Button>
          </Empty>
        </div>
      </>
    );
  return (
    <>
      <Side />
      <section aria-label="Reading" className="flex min-w-0 flex-1 flex-col bg-sheet">
        <div className="flex h-9 shrink-0 items-center gap-0.5 border-b bg-panel px-1.5">
          <IconButton label="Side panel" keys="Ctrl+B" onClick={() => set((s) => ({ panel: -s.panel }))}>
            <SidebarSimple size={16} />
          </IconButton>
          <h1 className="min-w-0 flex-1 truncate px-1 font-serif text-14 font-[560]">{card?.name}</h1>
          {data?.source.kind === "pdf" && (
            <Choice
              label="Show as"
              value={pageMode}
              options={[
                { value: "page", label: "Pages" },
                { value: "text", label: "Text" },
              ]}
              onChange={(v) => {
                set({ current: null });
                setPageMode(v);
              }}
            />
          )}
          {paged && (
            <IconButton
              label="Mark areas instead of words"
              aria-pressed={areas}
              onClick={() => setAreas(!areas)}
            >
              <BoundingBox size={16} />
            </IconButton>
          )}
          {image && (
            <Choice
              label="Zoom"
              value={String(zoom)}
              options={[
                { value: "1", label: "Fit" },
                { value: "1.5", label: "150%" },
                { value: "2.5", label: "250%" },
              ]}
              onChange={(v) => setZoom(Number(v))}
            />
          )}
          {editable && (
            <Button
              look="plain"
              aria-pressed={editing}
              title={keysFor("Ctrl+E")}
              onClick={() => setEditing(!editing)}
            >
              <PencilSimple size={15} />
              <span className="hidden min-[1160px]:inline">{editing ? "Stop editing" : "Edit text"}</span>
            </Button>
          )}
          {text && (
            <IconButton
              label="Find in this text"
              keys="Ctrl+F"
              onClick={() => setFinding(finding === null ? "" : null)}
            >
              <MagnifyingGlass size={15} />
            </IconButton>
          )}
          {data?.text !== null && (
            <IconButton label="Print with codes" keys="Ctrl+P" onClick={print}>
              <Printer size={16} />
            </IconButton>
          )}
          {data?.text !== null && (
            <Button look="plain" aria-pressed={suggesting} onClick={() => set({ suggesting: !suggesting })}>
              <Sparkle size={15} />
              <span className="hidden min-[1160px]:inline">Suggest</span>
            </Button>
          )}
          <DropMenu
            align="end"
            trigger={
              <button type="button" aria-label="More" className="btn btn-plain btn-icon">
                <DotsThree size={18} weight="bold" />
              </button>
            }
            items={card ? menu(card) : []}
          />
          <IconButton
            label="Details"
            aria-pressed={details && !suggesting}
            onClick={() => {
              const open = !details || suggesting;
              set({ ...(narrow ? { drawer: open } : { inspector: open }), suggesting: false });
            }}
          >
            <SidebarSimple size={16} className="-scale-x-100" />
          </IconButton>
        </div>
        {editing && (
          <div className="flex h-8 shrink-0 items-center gap-2 border-b bg-press px-3" role="status">
            <span className="truncate">You are editing the text. Codes stay on their words.</span>
            <Button
              look="plain"
              className="ml-auto h-6 text-ink underline"
              onClick={() => void settle().then(() => history("undo"))}
            >
              Undo
            </Button>
          </div>
        )}
        {finding !== null && text && (
          <FindBar
            value={finding}
            onChange={setFinding}
            onClose={() => {
              setFinding(null);
              backToText();
            }}
          />
        )}
        {q.error ? (
          <div className="p-6">
            <Fault
              error={asError(q.error)}
              action={<Button onClick={() => void q.refetch()}>Try again</Button>}
            />
          </div>
        ) : !data ? (
          <div className="grid flex-1 place-items-center">
            <Spinner size={18} />
          </div>
        ) : (
          <>
            {showLoom && size.w > 0 && <LoomHead plan={loom} width={size.w} right={size.w - right} />}
            <div
              ref={pane}
              className={cx("relative min-h-0 flex-1", (paged || image) && "weave bg-frame")}
              style={{ "--column": `${column}px`, "--pad": `${pad}px` } as React.CSSProperties}
            >
              {size.w > 0 &&
                (text ? (
                  <TextView
                    key={data.source.id}
                    data={data}
                    passages={passages}
                    editing={editing}
                    finding={finding}
                    offered={offered}
                    onReady={setApi}
                  />
                ) : paged ? (
                  <PdfView
                    key={`${data.source.id}${data.source.file}`}
                    data={data}
                    passages={passages}
                    width={column}
                    left={pad}
                    areas={areas}
                    onReady={setApi}
                  />
                ) : image ? (
                  <ImageView
                    key={`${data.source.id}${data.source.file}`}
                    data={data}
                    passages={passages}
                    width={column}
                    left={pad}
                    zoom={zoom}
                    onReady={setApi}
                  />
                ) : (
                  <div className="flex h-full">
                    <Empty
                      title="No transcript yet"
                      text="Add a subtitle file to follow the words while you listen, or type along. You can also mark time on the wave and code it directly."
                    >
                      <Button look="main" onClick={() => void attach(data.source.id)}>
                        Add a transcript file…
                      </Button>
                      <Button
                        className="h-[30px]"
                        onClick={() =>
                          void run({ op: "addText", sourceId: data.source.id }).then(
                            (c) => c && setEditing(true),
                          )
                        }
                      >
                        Type it here
                      </Button>
                    </Empty>
                  </div>
                ))}
              {showLoom && zoom === 1 && (
                <Loom
                  plan={loom}
                  passages={passages}
                  geometry={api.geometry}
                  scroller={api.scroller}
                  left={right}
                  height={size.h}
                  names={names.current}
                />
              )}
            </div>
            {media && (
              <Player
                key={`${data.source.id}${data.source.file}`}
                data={data}
                passages={passages}
                plan={loom}
              />
            )}
            <PassageBar
              hint={
                image
                  ? "Drag over the picture to mark an area, then type a code."
                  : media && data?.text === null
                    ? "Drag over the wave to mark a stretch, then type a code."
                    : "Mark a passage, then type a code. Or drag a code onto it."
              }
              words={words}
              vivo={vivo}
              memo={() => void memo()}
            />
            <Paper data={data} passages={passages} project={p.project.name} />
          </>
        )}
      </section>
      {(details || suggesting) && data && (
        <>
          <Splitter
            axis="x"
            label="Width of the details"
            onMove={(d) =>
              set((s) => ({ inspectorWidth: Math.max(220, Math.min(480, s.inspectorWidth - d)) }))
            }
          />
          <aside
            aria-label={suggesting ? "Suggestions" : selected ? "Passage" : "Source"}
            className="shrink-0 overflow-auto bg-panel"
            style={{ width: Math.min(inspectorWidth, innerWidth * 0.3) }}
          >
            {suggesting ? (
              <Suggest key={data.source.id} sourceId={data.source.id} list={offered} setList={setOffered} />
            ) : (
              <Inspector data={data} passages={passages} />
            )}
          </aside>
        </>
      )}
      {picking && <Picker words={picking.place.start === current?.start ? words : ""} />}
    </>
  );
}
