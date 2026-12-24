// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { DotsThree, Plus, X } from "@phosphor-icons/react";
import { useEffect, useMemo, useRef, useState } from "react";
import { PickMany, useCodeOptions } from "@/components/Pick";
import { Button, ContextMenu, cx, Draft, DropMenu, Empty, IconButton, Thread } from "@/components/ui";
import { editSet, run, useProject } from "@/lib/actions";
import { flat, tree } from "@/lib/codes";
import { carry, dropTarget, useDrag } from "@/lib/drag";
import { dyed, useDark } from "@/lib/dye";
import { plural } from "@/lib/format";
import type { Code, CodeSet } from "@/lib/ipc";
import { emptyQuery, go, set, useUi } from "@/lib/store";
import { MemoLinks } from "../read/Inspector";

const ROW = 26;
const BLOCK = 118;
const GAP = 22;
const codesOf = (t: CodeSet) => t.members.filter((m) => m.kind === "code").map((m) => m.id);

/** Codes as threads that gather into themes. A thread is thicker the more quotes it has. */
export default function Themes() {
  const p = useProject();
  const dark = useDark();
  const { codeId } = useUi();
  const options = useCodeOptions();
  const over = useDrag((s) => (s.over?.target === "theme" ? s.over.id : null));
  const dragging = useDrag((s) => s.load?.kind === "code");
  const [hover, setHover] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(900);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setWidth(el.clientWidth));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  const themes = useMemo(() => p.sets.filter((s) => s.kind === "theme"), [p.sets]);
  const sets = useRef(themes);
  sets.current = themes;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the target reads the latest themes itself
  useEffect(
    () =>
      dropTarget("theme", {
        accepts: (l, id) =>
          l.kind === "code" &&
          (id === "new" || !sets.current.some((t) => t.id === id && codesOf(t).includes(l.id))),
        drop: (l, id) => {
          if (l.kind !== "code") return;
          if (id === "new") return void create([l.id], l.label);
          const t = sets.current.find((x) => x.id === id);
          void run(
            { op: "setMember", setId: id, member: { kind: "code", id: l.id }, on: true },
            `“${l.label}” now belongs to ${t?.name}.`,
          );
        },
      }),
    [],
  );
  const create = (ids: string[], name = "New theme") =>
    run(
      {
        op: "saveSet",
        set: {
          id: "",
          name,
          description: "",
          kind: "theme",
          sort: sets.current.length,
          members: ids.map((id) => ({ kind: "code" as const, id })),
        },
      },
      "Theme added.",
    ).then((c) => c?.id && setChosen(c.id));

  const plan = useMemo(() => {
    const order = flat(tree(p.codes)).map((n) => n.code);
    const seen = new Set<string>();
    const rows: { code: Code; y: number }[] = [];
    const blocks: { t: CodeSet; y: number; top: number }[] = [];
    let y = 12;
    for (const t of themes) {
      const ids = new Set(codesOf(t));
      const mine = order.filter((c) => ids.has(c.id) && !seen.has(c.id));
      const h = Math.max(mine.length * ROW, BLOCK);
      const start = y + (h - mine.length * ROW) / 2;
      mine.forEach((code, i) => {
        seen.add(code.id);
        rows.push({ code, y: start + i * ROW });
      });
      blocks.push({ t, y: y + h / 2, top: y + (h - BLOCK) / 2 });
      y += h + GAP;
    }
    const loose = order.filter((c) => !seen.has(c.id) && c.codable);
    const looseAt = y;
    if (loose.length) y += 28;
    for (const code of loose) {
      rows.push({ code, y });
      y += ROW;
    }
    return { rows, blocks, loose: loose.length, looseAt, height: Math.max(y, looseAt + 120) + 24 };
  }, [p.codes, themes]);
  const at = new Map(plan.rows.map((r) => [r.code.id, r.y + ROW / 2]));
  const max = Math.max(1, ...Object.values(p.counts));
  const nameW = Math.min(280, Math.max(190, width * 0.28));
  const blockW = Math.min(340, Math.max(250, width * 0.34));
  const x0 = nameW + 8;
  const x1 = width - blockW - 28;
  const weight = (id: string) => 1.25 + 8 * Math.sqrt((p.counts[id] ?? 0) / max);
  const total = (t: CodeSet) => codesOf(t).reduce((n, id) => n + (p.counts[id] ?? 0), 0);
  const lit = hover ?? codeId;
  const theme = themes.find((t) => t.id === chosen);

  if (!p.codes.length)
    return (
      <div className="flex flex-1 bg-sheet">
        <Empty
          title="Themes are made of codes"
          text="Code some passages first. Then gather the codes that belong together here."
        >
          <Button look="main" onClick={() => go("read")}>
            Go to the texts
          </Button>
        </Empty>
      </div>
    );
  return (
    <>
      <section aria-label="Themes map" className="flex min-w-0 flex-1 flex-col bg-sheet">
        <header className="flex h-11 shrink-0 items-center gap-2 border-b px-5">
          <h1 className="font-serif text-17">Themes</h1>
          <p className="min-w-0 flex-1 truncate text-12 text-ink-2">
            Drag a code onto a theme. A thread is thicker the more quotes its code has.
          </p>
          <Button onClick={() => void create([])}>
            <Plus size={13} /> New theme
          </Button>
        </header>
        <div ref={box} className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto">
          <div className="relative" style={{ height: plan.height }}>
            <svg
              width={width}
              height={plan.height}
              className="pointer-events-none absolute inset-0"
              aria-hidden
            >
              {plan.blocks.flatMap(({ t, y }) => {
                const ids = codesOf(t)
                  .filter((id) => at.has(id))
                  .sort((a, b) => (at.get(a) ?? 0) - (at.get(b) ?? 0));
                const sum = ids.reduce((n, id) => n + weight(id) * 0.62, 0);
                let used = -sum / 2;
                return ids.map((id) => {
                  const w = weight(id);
                  const y0 = at.get(id) as number;
                  const y1 = y + used + (w * 0.62) / 2;
                  used += w * 0.62;
                  const c = p.codes.find((x) => x.id === id) as Code;
                  const on = !lit || lit === id;
                  const m = (x1 - x0) * 0.55;
                  return (
                    <path
                      key={t.id + id}
                      style={{
                        d: `path("M${x0} ${y0}C${x0 + m} ${y0} ${x1 - m} ${y1} ${x1} ${y1}")`,
                        transition: "d 200ms var(--out), stroke-opacity 150ms",
                      }}
                      fill="none"
                      stroke={dyed(c.colour, dark)}
                      strokeWidth={w}
                      strokeOpacity={on ? 1 : 0.35}
                    />
                  );
                });
              })}
              {plan.rows
                .filter((r) => !themes.some((t) => codesOf(t).includes(r.code.id)))
                .map((r) => (
                  <path
                    key={r.code.id}
                    d={`M${x0} ${r.y + ROW / 2}h${Math.min(90, (x1 - x0) * 0.35)}`}
                    stroke={dyed(r.code.colour, dark)}
                    strokeWidth={weight(r.code.id)}
                    strokeOpacity={!lit || lit === r.code.id ? 1 : 0.35}
                  />
                ))}
              {plan.blocks.map(({ t, y }) => {
                const h = Math.max(
                  14,
                  codesOf(t).reduce((n, id) => n + (at.has(id) ? weight(id) * 0.62 : 0), 0) + 6,
                );
                return codesOf(t).length ? (
                  <path
                    key={t.id}
                    d={`M${x1 - 1} ${y - h / 2}v${h}M${x1 + 3} ${y - h / 2}v${h}M${x1 + 7} ${y - h / 2}v${h}`}
                    stroke="var(--ink)"
                    strokeWidth={2}
                  />
                ) : null;
              })}
            </svg>
            {plan.loose > 0 && (
              <h2 className="absolute px-5 text-12 font-[450] text-ink-2" style={{ top: plan.looseAt + 6 }}>
                Not in a theme
              </h2>
            )}
            {plan.rows.map(({ code, y }) => {
              const mine = themes.filter((t) => codesOf(t).includes(code.id));
              return (
                <ContextMenu
                  key={code.id}
                  items={() => [
                    ...themes.map((t) => {
                      const on = mine.includes(t);
                      return {
                        label: t.name,
                        checked: on,
                        run: () =>
                          void run({
                            op: "setMember",
                            setId: t.id,
                            member: { kind: "code", id: code.id },
                            on: !on,
                          }),
                      };
                    }),
                    null,
                    { label: "New theme from this code", run: () => void create([code.id], code.name) },
                    {
                      label: "Show quotes",
                      run: () => go("quotes", { query: { ...emptyQuery, any: [code.id] } }),
                    },
                    { label: "Open in codebook", run: () => go("codebook", { codeId: code.id }) },
                  ]}
                  className="row absolute gap-1.5 pr-1"
                  style={{
                    top: y,
                    left: 12,
                    width: nameW - 8,
                    height: ROW,
                    minHeight: ROW,
                    transition: "top 200ms var(--out)",
                  }}
                  onPointerEnter={() => setHover(code.id)}
                  onPointerLeave={() => setHover(null)}
                  onPointerDown={(e) =>
                    carry(e, { kind: "code", id: code.id, label: code.name, colour: code.colour })
                  }
                >
                  <button
                    type="button"
                    className="min-w-0 flex-1 truncate py-1 pl-2 text-right -outline-offset-2"
                    title={`${code.name}: ${plural(p.counts[code.id] ?? 0, "coding")}`}
                    aria-pressed={codeId === code.id}
                    onClick={() => set({ codeId: codeId === code.id ? null : code.id })}
                  >
                    {code.name}
                  </button>
                  <span className="min-w-5 text-right text-12 text-ink-3">{p.counts[code.id] ?? 0}</span>
                  <Thread colour={code.colour} />
                </ContextMenu>
              );
            })}
            {plan.blocks.map(({ t, top }) => {
              const ids = codesOf(t);
              return (
                <div
                  key={t.id}
                  data-drop="theme"
                  data-id={t.id}
                  className={cx(
                    "absolute rounded-[3px] py-1 pr-1 pl-2",
                    over === t.id
                      ? "bg-press outline-2 outline-thread"
                      : dragging && "outline outline-line-2",
                  )}
                  style={{
                    top,
                    left: x1 + 14,
                    width: blockW,
                    height: BLOCK,
                    transition: "top 200ms var(--out)",
                  }}
                >
                  <div className="flex items-center gap-1">
                    <Draft
                      value={t.name}
                      aria-label="Name of the theme"
                      className="bare -ml-2 font-serif text-17"
                      onSave={(name) => void editSet(t.id, { name })}
                    />
                    <DropMenu
                      align="end"
                      trigger={
                        <button
                          type="button"
                          aria-label={`More for ${t.name}`}
                          className="btn btn-plain btn-icon"
                        >
                          <DotsThree size={18} weight="bold" />
                        </button>
                      }
                      items={[
                        {
                          label: "Read all its quotes",
                          disabled: !ids.length,
                          run: () => go("quotes", { query: { ...emptyQuery, any: ids, subcodes: false } }),
                        },
                        { label: "Description and memos", run: () => setChosen(t.id) },
                        null,
                        {
                          label: "Remove theme, keep its codes",
                          danger: true,
                          run: () =>
                            void run(
                              { op: "deleteSets", ids: [t.id] },
                              `Theme “${t.name}” removed. Its codes stay.`,
                            ),
                        },
                      ]}
                    />
                  </div>
                  <p
                    title={t.description}
                    className="line-clamp-2 min-h-[36px] font-serif text-14 leading-[18px] text-ink-2"
                  >
                    {t.description}
                  </p>
                  <div className="mt-1 flex items-center gap-2">
                    <PickMany
                      label={`Codes of ${t.name}`}
                      className="w-[104px]"
                      options={options}
                      value={ids}
                      text={ids.length ? "Change codes" : "Add codes"}
                      onChange={(v) => {
                        const added = v.find((x) => !ids.includes(x));
                        const gone = ids.filter((x) => !v.includes(x));
                        if (added)
                          void run({
                            op: "setMember",
                            setId: t.id,
                            member: { kind: "code", id: added },
                            on: true,
                          });
                        else if (gone.length)
                          void run({
                            op: "saveSet",
                            set: {
                              ...t,
                              members: t.members.filter((m) => m.kind !== "code" || !gone.includes(m.id)),
                            },
                          });
                      }}
                    />
                    <span className="truncate text-12 text-ink-2">
                      {plural(ids.length, "code")}, {plural(total(t), "quote")}
                    </span>
                  </div>
                </div>
              );
            })}
            <button
              type="button"
              data-drop="theme"
              data-id="new"
              className={cx(
                "absolute flex h-[76px] items-center justify-center rounded-[3px] border border-line-2 border-dashed text-ink-2 hover:bg-hover hover:text-ink",
                over === "new" && "border-thread bg-press text-ink",
              )}
              style={{ top: plan.looseAt + 14, left: x1 + 14, width: blockW }}
              onClick={() => void create([])}
            >
              {dragging ? "Drop here to start a theme" : "New theme"}
            </button>
          </div>
        </div>
      </section>
      {theme && (
        <aside
          aria-label="Theme"
          className="flex w-[290px] shrink-0 flex-col gap-3 overflow-auto border-l bg-panel p-3"
        >
          <div className="flex items-start">
            <h2 className="flex-1 font-serif text-17 leading-[1.3]">{theme.name}</h2>
            <IconButton label="Close" onClick={() => setChosen(null)}>
              <X size={14} />
            </IconButton>
          </div>
          <Draft
            key={theme.id}
            area
            rows={8}
            value={theme.description}
            aria-label="Description of the theme"
            placeholder="What holds these codes together?"
            onSave={(description) => void editSet(theme.id, { description })}
          />
          <MemoLinks kind="set" id={theme.id} />
        </aside>
      )}
    </>
  );
}
