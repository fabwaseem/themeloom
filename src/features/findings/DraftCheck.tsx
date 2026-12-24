// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CheckCircle, Copy, FileText, Warning, XCircle } from "@phosphor-icons/react";
import { useMemo, useState } from "react";
import { Button, Choice, cx, Empty } from "@/components/ui";
import { copyText, fail, settle, useProject, work } from "@/lib/actions";
import { Units } from "@/lib/anchor";
import { clock, plural } from "@/lib/format";
import { api, type DraftCheck as Check, type Flag } from "@/lib/ipc";
import { jump, set, useUi } from "@/lib/store";
import { SaveAs } from "../analysis/parts";
import { WeighMenu } from "./Weigh";

async function check(from: { path: string } | { text: string }) {
  await settle();
  const checked = await work("Checking quotations", (job, tick) => api.checkDraft(from, job, tick));
  if (checked) set({ draft: { checked, path: "path" in from ? from.path : null } });
}
async function choose() {
  try {
    const [path] = await api.pickFiles("draft");
    if (path) await check({ path });
  } catch (e) {
    fail(e);
  }
}

const good = (c: Check) => c.verdict === "exact" && !c.flags.length;

function useSays() {
  const p = useProject();
  const name = (ids: string[]) =>
    ids
      .map((i) => p.cases.find((c) => c.id === i)?.name)
      .filter(Boolean)
      .join(" and ");
  return (c: Check, f: Flag) =>
    ({
      meaning: "A word that can turn the meaning around differs.",
      person: `You name ${name([c.named ?? ""])}, but ${name(c.cases) || "somebody else"} said this.`,
      interviewer: "These are the words of the interviewer.",
      order: "The parts around the ellipsis stand in another order in the text.",
      spliced: "The parts around the ellipsis come from different texts.",
    })[f];
}

function Row({ c, units }: { c: Check; units: Units }) {
  const p = useProject();
  const says = useSays();
  const place = c.places[0];
  const source = p.sources.find((s) => s.id === place?.sourceId)?.name;
  // Enough of the manuscript around the quotation to find it again.
  const before = units
    .slice(Math.max(0, c.start - 90), c.start)
    .split("\n")
    .at(-1)
    ?.replace(/^\S*\s/, "");
  const after = units.slice(c.end, Math.min(units.points, c.end + 70)).split("\n")[0];
  const said = (kind: string) =>
    c.pieces.flatMap((x) => (x.kind === kind ? [x.text.trim()] : [])).join("”, “");
  const [lost, added] = [said("theirs"), said("yours")];
  const [Icon, tone, word] =
    c.verdict === "missing"
      ? [XCircle, "text-fault", "Not found in any text"]
      : good(c)
        ? [CheckCircle, "text-ink-2", "Word for word"]
        : [
            Warning,
            "text-fault",
            c.verdict === "exact"
              ? "Word for word, but look again"
              : `${plural(c.off, "word")} differ${c.off === 1 ? "s" : ""}`,
          ];
  return (
    <article className="border-b px-5 py-3.5 [content-visibility:auto] [contain-intrinsic-size:auto_120px]">
      <p className={cx("flex items-center gap-1.5 font-semibold", tone)}>
        <Icon size={15} /> {word}
      </p>
      <div className="grid gap-x-10 min-[1000px]:grid-cols-2">
        <div>
          <p className="selectable mt-1.5 max-w-[72ch] font-serif text-[15px] leading-[1.55] break-words">
            <span className="text-ink-2">{before}</span>
            {c.pieces.length ? (
              c.pieces.map((x, i) =>
                x.kind === "theirs" ? (
                  <ins
                    // biome-ignore lint/suspicious/noArrayIndexKey: pieces never move
                    key={i}
                    className="mr-1 border border-dashed border-ink-2 px-0.5 text-ink-2 no-underline"
                    title="Left out of the manuscript"
                  >
                    {x.text.trim()}
                  </ins>
                ) : x.kind === "yours" ? (
                  // biome-ignore lint/suspicious/noArrayIndexKey: pieces never move
                  <del key={i} className="mr-1 text-fault" title="In the manuscript">
                    {x.text.trim()}
                  </del>
                ) : (
                  // biome-ignore lint/suspicious/noArrayIndexKey: pieces never move
                  <span key={i}>{x.kind === "gap" ? " … " : x.text}</span>
                ),
              )
            ) : (
              <span>{c.text}</span>
            )}
            <span className="text-ink-2">{after}</span>
          </p>
          {(lost || added) && (
            <p className="mt-1 text-pretty">
              {lost && `Left out: “${lost}”. `}
              {added && `Not in the transcript: “${added}”.`}
            </p>
          )}
          {c.flags.map((f) => (
            <p key={f} className="mt-1 text-pretty">
              {says(c, f)}
            </p>
          ))}
          {c.verdict === "missing" && (
            <p className="mt-1 max-w-[65ch] text-pretty text-ink-2">
              Nobody in this project said this. It may come from the literature, be paraphrased, or be
              invented.
            </p>
          )}
        </div>
        {c.said && (
          <div className="mt-1.5 max-[999px]:mt-2 max-[999px]:border-t max-[999px]:pt-2">
            <p className="selectable max-w-[72ch] font-serif text-[15px] leading-[1.55] break-words text-ink-2">
              {c.said[0]}
              <span className="bg-select text-ink">{c.said[1]}</span>
              {c.said[2]}
            </p>
            {place && (
              <div className="mt-1.5 flex flex-wrap items-center gap-x-1 text-12 text-ink-2">
                <button
                  type="button"
                  className="mr-2 hover:text-ink hover:underline"
                  onClick={() => jump(place.sourceId, { start: place.start, end: place.end })}
                >
                  {[
                    source,
                    c.timeMs !== null ? clock(c.timeMs) : c.line !== null ? `paragraph ${c.line}` : "",
                  ]
                    .filter(Boolean)
                    .join(", ")}
                </button>
                {c.times > 1 && <span className="mr-2">Said in {c.times} places</span>}
                <WeighMenu place={place} />
                {c.verdict !== "exact" && (
                  <Button
                    look="plain"
                    className="h-6 text-12"
                    onClick={() => void api.rightWords(c.places).then(copyText, fail)}
                  >
                    <Copy size={13} /> Copy the exact words
                  </Button>
                )}
              </div>
            )}
          </div>
        )}
      </div>
    </article>
  );
}

function Start() {
  const [text, setText] = useState("");
  const [paste, setPaste] = useState(false);
  if (paste)
    return (
      <div className="flex min-w-0 flex-1 flex-col gap-3 p-5">
        <label htmlFor="draft-text">Paste the part of your manuscript that has quotations</label>
        <textarea
          id="draft-text"
          // biome-ignore lint/a11y/noAutofocus: the user just asked to paste
          autoFocus
          className="input min-h-0 flex-1 !resize-none"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <div className="flex justify-end gap-2">
          <Button onClick={() => setPaste(false)}>Back</Button>
          <Button look="main" disabled={!text.trim()} onClick={() => void check({ text })}>
            Check quotations
          </Button>
        </div>
      </div>
    );
  return (
    <Empty
      title="Is every quotation right?"
      text="Give Themeloom your chapter or report. It looks up each quotation in your transcripts and shows wrong words, a lost “not”, quotes credited to the wrong person, and quotes that nobody said. The file is read on this computer and not kept."
    >
      <Button look="main" onClick={() => void choose()}>
        Choose a manuscript…
      </Button>
      <Button onClick={() => setPaste(true)}>Paste text</Button>
    </Empty>
  );
}

export function DraftCheck() {
  const draft = useUi((s) => s.draft);
  const [which, setWhich] = useState<"look" | "all">("look");
  const units = useMemo(() => new Units(draft?.checked.text ?? ""), [draft]);
  if (!draft) return <Start />;
  const { checked, path } = draft;
  const quotes = checked.checks.filter((c) => c.verdict !== "term");
  const bad = quotes.filter((c) => !good(c));
  const list = which === "look" ? bad : quotes;
  const n = (f: (c: Check) => boolean) => quotes.filter(f).length;
  const parts = [
    [n(good), "word for word"],
    [n((c) => c.verdict === "changed"), "with other words"],
    [n((c) => c.verdict === "exact" && c.flags.length > 0), "to look at again"],
    [n((c) => c.verdict === "missing"), "not found"],
  ] as const;
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <header className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 border-b px-5 py-2.5">
        <div className="min-w-[240px] flex-1">
          <h1 className="flex items-center gap-1.5 font-serif text-17">
            <FileText size={16} className="shrink-0" /> <span className="truncate">{checked.name}</span>
          </h1>
          <p role="status" className="text-12 text-pretty text-ink-2">
            {plural(quotes.length, "quotation")} in {plural(checked.words, "word")}:{" "}
            {parts
              .filter(([k]) => k)
              .map(([k, w]) => `${k} ${w}`)
              .join(", ") || "none found"}
            . Letter case and punctuation are not compared.
          </p>
        </div>
        {quotes.length > 0 && (
          <Choice
            label="Which quotations"
            value={which}
            options={[
              { value: "look", label: `To look at (${bad.length})` },
              { value: "all", label: "All" },
            ]}
            onChange={setWhich}
          />
        )}
        <SaveAs wanted={{ kind: "draft" }} name="Quotations checked" disabled={!quotes.length} />
        {path && <Button onClick={() => void check({ path })}>Check again</Button>}
        <Button onClick={() => set({ draft: null })}>Another…</Button>
      </header>
      {list.length > 0 && (
        <div className="hidden shrink-0 grid-cols-2 gap-x-10 border-b bg-panel px-5 py-1.5 text-12 text-ink-2 min-[1000px]:grid">
          <span>Your manuscript</span>
          <span>The transcript</span>
        </div>
      )}
      {list.length ? (
        <div key={which} className="min-h-0 flex-1 overflow-auto">
          {list.map((c) => (
            <Row key={c.start} c={c} units={units} />
          ))}
        </div>
      ) : quotes.length ? (
        <Empty
          title="Every quotation is right"
          text={`All ${quotes.length} match the transcripts word for word and name the right person.`}
        >
          <Button onClick={() => setWhich("all")}>Show them</Button>
        </Empty>
      ) : (
        <Empty
          title="No quotations found"
          text="Themeloom looks for words in quotation marks and for paragraphs that repeat a transcript."
        />
      )}
    </div>
  );
}
