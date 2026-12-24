// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ArrowDown, ArrowUp, DotsThree, Plus, Warning } from "@phosphor-icons/react";
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useRef, useState } from "react";
import { CodeField, PickMany } from "@/components/Pick";
import {
  Button,
  ContextMenu,
  cx,
  Draft,
  DropMenu,
  Empty,
  Fault,
  Field,
  type Item,
  Spinner,
  Thread,
} from "@/components/ui";
import { copyText, editFinding, run, useProject } from "@/lib/actions";
import { dyed, useDark } from "@/lib/dye";
import { plural, when } from "@/lib/format";
import {
  api,
  asError,
  type Finding,
  type FindingCard,
  type Quote,
  type Stance,
  type Story,
  type Weighed,
} from "@/lib/ipc";
import { isDelete } from "@/lib/platform";
import { emptyQuery, go, jump, set, useUi } from "@/lib/store";
import { placeName, quoteText } from "../quotes/QuoteRow";
import { newFinding, STANCES, weigh } from "./Weigh";

/** Every quote is a thread: support stands above the line, objections hang below, hollow ones wait. */
function Balance({ above, below, open }: { above: string[]; below: string[]; open: number }) {
  const dark = useDark();
  const col = (c: string) => (c.startsWith("#") ? dyed(c, dark) : c);
  const wait = Math.min(open, 40);
  const n = Math.max(above.length, below.length);
  const width = (n + wait) * 6 + (n && wait ? 6 : 0);
  return (
    <svg
      width={Math.max(6, width)}
      height={35}
      role="img"
      aria-label={`${above.length} for, ${below.length} against, ${open} not weighed`}
      className="max-w-full shrink-0"
    >
      {above.map((c, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: threads have no identity
        <rect key={i} x={i * 6} y={0} width={4} height={16} rx={1} fill={col(c)} />
      ))}
      <path d={`M0 17.5H${Math.max(6, width)}`} stroke="var(--line-2)" />
      {below.map((c, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: threads have no identity
        <rect key={i} x={i * 6} y={19} width={4} height={16} rx={1} fill={col(c)} />
      ))}
      {Array.from({ length: wait }, (_, i) => (
        <rect
          // biome-ignore lint/suspicious/noArrayIndexKey: threads have no identity
          key={i}
          x={(n ? n * 6 + 6 : 0) + i * 6 + 0.5}
          y={8.5}
          width={3}
          height={18}
          rx={1}
          fill="var(--sheet)"
          stroke="var(--ink-3)"
        />
      ))}
    </svg>
  );
}

const inks = (n: number) => Array<string>(n).fill("var(--thread)");

function List({ cards, at }: { cards: FindingCard[]; at: string }) {
  const move = (i: number, d: number) => {
    const ids = cards.map((c) => c.finding.id);
    const [x] = ids.splice(i, 1);
    ids.splice(i + d, 0, x as string);
    void run({ op: "orderFindings", ids });
  };
  return (
    <aside
      aria-label="List of findings"
      className="flex w-[27%] max-w-[330px] min-w-[210px] flex-col border-r bg-panel"
    >
      <div className="min-h-0 flex-1 overflow-auto p-1.5">
        {cards.map((c, i) => (
          <ContextMenu
            key={c.finding.id}
            items={() => [
              { label: "Move up", icon: <ArrowUp size={14} />, disabled: i === 0, run: () => move(i, -1) },
              {
                label: "Move down",
                icon: <ArrowDown size={14} />,
                disabled: i === cards.length - 1,
                run: () => move(i, 1),
              },
              null,
              remove(c.finding),
            ]}
          >
            <button
              type="button"
              aria-current={c.finding.id === at || undefined}
              className="row w-full flex-col !items-start gap-1.5 px-2.5 py-2 text-left"
              onClick={() => set({ findingId: c.finding.id })}
            >
              <span className="flex gap-2 font-serif text-[15px] leading-[1.35]">
                <span className="text-ink-2">{i + 1}.</span>
                <span className="line-clamp-4">{c.finding.claim}</span>
              </span>
              <Balance above={inks(c.supports)} below={inks(c.against)} open={c.waiting} />
              <span className="text-12 text-ink-2">
                {c.supports} for, {c.against} against
                {c.waiting ? `, ${c.waiting} to weigh` : ""}
              </span>
              {c.changed > 0 && (
                <span className="flex items-center gap-1 text-12 text-fault">
                  <Warning size={13} /> {plural(c.changed, "quote")} edited since
                </span>
              )}
            </button>
          </ContextMenu>
        ))}
      </div>
      <div className="border-t p-2">
        <Button className="w-full" onClick={() => void newFinding()}>
          <Plus size={13} /> New finding
        </Button>
      </div>
    </aside>
  );
}

const remove = (f: Finding): Item => ({
  label: "Delete finding",
  danger: true,
  run: () => void run({ op: "deleteFindings", ids: [f.id] }, "Finding deleted. Its quotes stay coded."),
});

const Names = ({ ids }: { ids: string[] }) => {
  const p = useProject();
  return ids.map((id, i) => (
    <span key={id}>
      {i > 0 && ", "}
      <button
        type="button"
        className="text-ink underline decoration-line-2 underline-offset-2 hover:decoration-ink"
        onClick={() => go("cases", { caseId: id })}
      >
        {p.cases.find((c) => c.id === id)?.name}
      </button>
    </span>
  ));
};

/** One quote with the buttons to weigh it. The keys F, A and S do the same. */
function Row({
  q,
  stance,
  chosen,
  onChoose,
  onWeigh,
  children,
}: {
  q: Quote;
  stance: Stance | null;
  chosen: boolean;
  onChoose: () => void;
  onWeigh: (s: Stance | null) => void;
  children?: ReactNode;
}) {
  const p = useProject();
  const source = p.sources.find((s) => s.id === q.place.sourceId)?.name;
  const cases = q.cases
    .map((c) => p.cases.find((x) => x.id === c)?.name)
    .filter((n) => n && !source?.includes(n));
  const open = () => jump(q.place.sourceId, { id: q.selectionId });
  return (
    <article
      data-quote
      // biome-ignore lint/a11y/noNoninteractiveTabindex: arrows and letters act on the quote in focus
      tabIndex={0}
      aria-current={chosen || undefined}
      className="border-b px-5 py-3 -outline-offset-2 hover:bg-hover aria-[current=true]:bg-hover"
      onFocus={onChoose}
      onKeyDown={(e) => {
        if (e.target !== e.currentTarget || e.ctrlKey || e.metaKey || e.altKey) return;
        const s = STANCES.find((x) => x.key === e.key.toUpperCase());
        if (s) onWeigh(s.value);
        else if (isDelete(e) && stance) onWeigh(null);
        else if (e.key === "Enter") open();
        else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
          const all = [...document.querySelectorAll<HTMLElement>("[data-quote]")];
          all[all.indexOf(e.currentTarget) + (e.key === "ArrowDown" ? 1 : -1)]?.focus();
        } else return;
        e.preventDefault();
      }}
    >
      <p className="line-clamp-6 max-w-[68ch] font-serif text-[15px] leading-[1.5] whitespace-pre-line">
        {quoteText(q)}
      </p>
      {children}
      <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-12 text-ink-2">
        <button
          type="button"
          className="hover:text-ink hover:underline"
          title="Show in the text"
          onClick={open}
        >
          {[...cases, placeName(q, source)].join(", ")}
        </button>
        <div role="group" aria-label="Weigh this quote" className="ml-auto flex">
          {STANCES.map((s) => (
            <button
              key={s.value}
              type="button"
              title={`${s.label} (${s.key})`}
              aria-pressed={stance === s.value}
              className="btn -ml-px h-6 !rounded-none px-2 text-12 first:!rounded-l-[3px] last:!rounded-r-[3px] aria-pressed:!bg-thread aria-pressed:!text-on-thread"
              onClick={() => onWeigh(stance === s.value ? null : s.value)}
            >
              {s.short}
            </button>
          ))}
        </div>
      </div>
    </article>
  );
}

/** The way back from a weighed quote: who said it, who coded it, what the code was called before. */
function Trail({ story, x }: { story: Story; x: Weighed | undefined }) {
  const p = useProject();
  if (!x)
    return (
      <p className="p-4 text-pretty text-ink-2">
        Choose a weighed quote to see where it comes from and which decisions led to it.
      </p>
    );
  const source = p.sources.find((s) => s.id === x.quote.place.sourceId);
  const codes = new Set(x.coded.map((c) => c.codeId));
  // A code that was merged brings the decisions about its parts along.
  for (let n = -1; n !== codes.size; ) {
    n = codes.size;
    for (const d of story.decisions)
      if (d.kind === "code" && d.about.length > 1 && d.about.some((a) => codes.has(a)))
        for (const a of d.about) codes.add(a);
  }
  const steps: { at: string; what: ReactNode; by?: string; reason?: string; key: string }[] = [
    ...x.coded.map((c) => {
      const code = p.codes.find((k) => k.id === c.codeId);
      return {
        key: `c${c.codeId}${c.by}`,
        at: c.at,
        by: c.by,
        what: (
          <>
            Coded as {c.earlier.length ? <>“{c.earlier[0]?.was}”, now </> : null}
            <button
              type="button"
              className="inline-flex items-baseline gap-1 font-semibold hover:underline"
              onClick={() => go("codebook", { codeId: c.codeId })}
            >
              {code && <Thread colour={code.colour} size={10} />}
              {code?.name}
            </button>
          </>
        ),
      };
    }),
    ...story.decisions
      .filter((d) =>
        d.kind === "code"
          ? d.about.some((a) => codes.has(a))
          : d.about.includes(x.evidence.selectionId) && d.kind === "finding",
      )
      .map((d) => ({ key: `d${d.seq}`, at: d.at, what: d.what, by: d.user, reason: d.reason })),
  ].sort((a, b) => a.at.localeCompare(b.at));
  return (
    <div className="flex flex-col gap-4 p-4">
      <div>
        <h2 className="mb-1">Where this quote comes from</h2>
        <button
          type="button"
          className="text-left text-ink-2 hover:text-ink hover:underline"
          onClick={() => jump(x.quote.place.sourceId, { id: x.quote.selectionId })}
        >
          {placeName(x.quote, source?.name)}
        </button>
      </div>
      <Draft
        key={x.evidence.id}
        area
        rows={3}
        value={x.evidence.note}
        aria-label="Why this quote counts"
        placeholder="Why this quote counts, or what limits it"
        onSave={(note) => void run({ op: "saveEvidence", id: x.evidence.id, note })}
      />
      <ol className="flex flex-col">
        {steps.map((s) => (
          <li key={s.key} className="relative border-t py-2 text-pretty">
            <div className="selectable">{s.what}</div>
            {s.reason && <p className="selectable mt-1 font-serif text-14 leading-[1.45]">{s.reason}</p>}
            <p className="mt-0.5 text-12 text-ink-2">{[when(s.at), s.by].filter(Boolean).join(", ")}</p>
          </li>
        ))}
      </ol>
    </div>
  );
}

function Detail({ story, n }: { story: Story; n: number }) {
  const p = useProject();
  const f = story.finding;
  const [chosen, choose] = useState<string | null>(null);
  const [most, setMost] = useState(20);
  const box = useRef<HTMLDivElement>(null);
  const weighed = story.weighed.find((x) => x.evidence.id === chosen) ?? story.weighed[0];
  const first = (q: Quote) => p.codes.find((c) => c.id === q.codes[0]?.codeId)?.colour ?? "var(--thread)";
  const of = (s: Stance) => story.weighed.filter((x) => x.evidence.stance === s);
  const total = story.weighed.length + story.waiting.length;
  /** The next quote takes the focus, so a pile can be weighed without the mouse. */
  const put = async (q: Quote, s: Stance | null) => {
    const rows = [...(box.current?.querySelectorAll<HTMLElement>("[data-waiting] [data-quote]") ?? [])];
    const at = rows.findIndex((r) => r.contains(document.activeElement));
    await weigh(f.id, [q.place], s);
    if (at < 0) return;
    requestAnimationFrame(() => {
      const now = box.current?.querySelectorAll<HTMLElement>("[data-waiting] [data-quote]");
      now?.[Math.min(at, now.length - 1)]?.focus();
    });
  };
  const themes = p.sets.filter((s) => s.kind === "theme");
  const ids = (kind: string) => f.rests.filter((r) => r.kind === kind).map((r) => r.id);
  const rest = (codes: string[], sets: string[]) =>
    void editFinding(f.id, {
      rests: [
        ...codes.map((id) => ({ kind: "code" as const, id })),
        ...sets.map((id) => ({ kind: "set" as const, id })),
      ],
    });
  const section = (s: Stance, title: string, none?: string) => {
    const list = of(s);
    if (!list.length && !none) return null;
    return (
      <section aria-label={title}>
        <h2 className="border-b bg-sheet px-5 pt-5 pb-1.5">
          {title} <span className="font-normal text-ink-2">{list.length || ""}</span>
        </h2>
        {!list.length && <p className="px-5 py-3 text-pretty text-ink-2">{none}</p>}
        {list.map((x) => (
          <Row
            key={x.evidence.id}
            q={x.quote}
            stance={s}
            chosen={x === weighed}
            onChoose={() => choose(x.evidence.id)}
            onWeigh={(to) => void weigh(f.id, [x.quote.place], to)}
          >
            {x.evidence.note && (
              <p className="mt-1 max-w-[68ch] font-serif text-14 text-ink-2 italic">{x.evidence.note}</p>
            )}
            {x.changed && (
              <div className="mt-2 flex items-start gap-2 text-12">
                <Warning size={14} className="mt-px shrink-0 text-fault" />
                <p className="min-w-0 flex-1 text-pretty">
                  The text was edited after you weighed this. It read: “{x.evidence.words}”
                </p>
                <Button
                  className="h-6 text-12"
                  onClick={() => void run({ op: "acceptWords", id: x.evidence.id }, "The new words count.")}
                >
                  Still counts
                </Button>
              </div>
            )}
          </Row>
        ))}
      </section>
    );
  };
  return (
    <>
      <div ref={box} className="min-w-0 flex-1 overflow-auto pb-10">
        <header className="px-5 pt-5">
          <div className="flex items-start gap-2">
            <Draft
              key={f.id}
              area
              rows={1}
              value={f.claim}
              aria-label={`Finding ${n}`}
              className="bare -mx-2 field-sizing-content !min-h-0 resize-none !text-22 !leading-[1.3]"
              onSave={(claim) => void editFinding(f.id, { claim })}
            />
            <DropMenu
              align="end"
              trigger={
                <button
                  type="button"
                  aria-label="More for this finding"
                  className="btn btn-plain btn-icon mt-1"
                >
                  <DotsThree size={18} weight="bold" />
                </button>
              }
              items={[
                {
                  label: "Copy with its quotes",
                  run: () =>
                    void copyText(
                      [
                        f.claim,
                        f.reading,
                        ...of("for").map(
                          (x) =>
                            `“${quoteText(x.quote)}” (${placeName(x.quote, p.sources.find((s) => s.id === x.quote.place.sourceId)?.name)})`,
                        ),
                      ]
                        .filter(Boolean)
                        .join("\n\n"),
                    ),
                },
                {
                  label: "Show its codes in Quotes",
                  disabled: !ids("code").length,
                  run: () => go("quotes", { query: { ...emptyQuery, any: ids("code") } }),
                },
                null,
                remove(f),
              ]}
            />
          </div>
          <Draft
            key={`${f.id}r`}
            area
            rows={2}
            value={f.reading}
            aria-label="What you make of it"
            placeholder="What you make of it"
            className="bare -mx-2 mt-1 !w-[calc(100%+16px)] field-sizing-content resize-none"
            onSave={(reading) => void editFinding(f.id, { reading })}
          />
          <div className="mt-3 flex flex-wrap gap-3">
            <Field label="Rests on these codes" className="min-w-[220px] flex-1">
              {() => (
                <CodeField
                  label="Rests on these codes"
                  value={ids("code")}
                  onChange={(c) => rest(c, ids("set"))}
                />
              )}
            </Field>
            {themes.length > 0 && (
              <Field label="And these themes" className="w-[180px]">
                {() => (
                  <PickMany
                    label="And these themes"
                    none="None"
                    options={themes.map((t) => ({ id: t.id, name: t.name }))}
                    value={ids("set")}
                    onChange={(s) => rest(ids("code"), s)}
                  />
                )}
              </Field>
            )}
          </div>
          {total > 0 && (
            <div className="mt-4 flex flex-wrap items-center gap-x-5 gap-y-2">
              <Balance
                above={of("for").map((x) => first(x.quote))}
                below={of("against").map((x) => first(x.quote))}
                open={story.waiting.length}
              />
              <p className="max-w-[60ch] min-w-[200px] flex-1 text-pretty text-ink-2">
                {story.waiting.length
                  ? `${story.weighed.length} of ${plural(total, "quote")} weighed. `
                  : `All ${plural(total, "quote")} weighed. `}
                {story.casesFor.length > 0 && (
                  <>
                    Supported by <Names ids={story.casesFor} />.{" "}
                  </>
                )}
                {story.casesAgainst.length > 0 && (
                  <>
                    Spoken against by <Names ids={story.casesAgainst} />.{" "}
                  </>
                )}
                {story.silent.length > 0 && (
                  <>
                    Nothing weighed from <Names ids={story.silent} />.
                  </>
                )}
              </p>
            </div>
          )}
        </header>
        {!f.rests.length && !story.weighed.length && (
          <p className="mx-5 mt-5 max-w-[60ch] border-t pt-4 text-pretty text-ink-2">
            Add the codes this finding rests on. Their quotes then wait here, and you decide for each whether
            it supports the finding or speaks against it.
          </p>
        )}
        {section("for", "What supports it")}
        {(story.weighed.length > 0 || story.waiting.length > 0) &&
          section(
            "against",
            "What speaks against it",
            "Nothing yet. A reader will ask whether you looked, so weigh the quotes that do not fit as well.",
          )}
        {story.waiting.length > 0 && (
          <section aria-label="Not weighed yet" data-waiting>
            <h2 className="border-b px-5 pt-5 pb-1.5">
              Not weighed yet <span className="font-normal text-ink-2">{story.waiting.length}</span>
            </h2>
            {story.waiting.slice(0, most).map((q) => (
              <Row
                key={q.selectionId}
                q={q}
                stance={null}
                chosen={false}
                onChoose={() => {}}
                onWeigh={(s) => void put(q, s)}
              />
            ))}
            {story.waiting.length > most && (
              <Button className="mx-5 mt-3" onClick={() => setMost((m) => m + 40)}>
                Show more
              </Button>
            )}
          </section>
        )}
        {section("aside", "Set aside")}
      </div>
      <aside
        aria-label="Trail of the chosen quote"
        className="w-[27%] max-w-[340px] min-w-[230px] shrink-0 overflow-auto border-l bg-panel"
      >
        <Trail story={story} x={weighed} />
      </aside>
    </>
  );
}

export function Claims() {
  const p = useProject();
  const at = useUi((s) => s.findingId);
  const cards = useQuery({ queryKey: ["p", "findings"], queryFn: api.findingCards });
  const f = p.findings.find((x) => x.id === at) ?? p.findings[0];
  const story = useQuery({
    queryKey: ["p", "story", f?.id],
    queryFn: () => api.story(f?.id as string),
    enabled: !!f,
    placeholderData: (d) => (d?.finding.id === f?.id ? d : undefined),
  });
  const error = cards.error ?? (f ? story.error : null);
  if (error)
    return (
      <div className="p-5">
        <Fault
          error={asError(error)}
          action={<Button onClick={() => void cards.refetch()}>Try again</Button>}
        />
      </div>
    );
  if (!f)
    return (
      <Empty
        title="What did you find?"
        text="Write each finding as one sentence and name the codes it rests on. Themeloom then lays out every quote, for and against, so you can show how you got there."
      >
        <Button look="main" onClick={() => void newFinding()}>
          Write the first finding
        </Button>
      </Empty>
    );
  return (
    <>
      <List cards={cards.data ?? []} at={f.id} />
      {story.data ? (
        <Detail key={f.id} story={story.data} n={p.findings.indexOf(f) + 1} />
      ) : (
        <div className={cx("grid flex-1 place-items-center")}>
          <Spinner size={18} />
        </div>
      )}
    </>
  );
}
