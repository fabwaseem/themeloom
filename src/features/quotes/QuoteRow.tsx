// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Copy, NotePencil, Star } from "@phosphor-icons/react";
import { cx, IconButton, Thread } from "@/components/ui";
import { copyText, useProject } from "@/lib/actions";
import { clock } from "@/lib/format";
import type { Quote } from "@/lib/ipc";
import { jump } from "@/lib/store";
import { WeighMenu } from "../findings/Weigh";

export const placeName = (q: Quote, source?: string) =>
  [
    source,
    q.place.page !== null
      ? `page ${q.place.page}`
      : q.timeMs !== null
        ? clock(q.timeMs)
        : q.line !== null
          ? `paragraph ${q.line}`
          : null,
  ]
    .filter(Boolean)
    .join(", ");

export const quoteText = (q: Quote) =>
  q.text ||
  (q.place.x1 !== null
    ? "Area in a picture"
    : q.place.t1 !== null
      ? `Recording, ${clock(q.place.t1)} to ${clock(q.place.t2 ?? 0)}`
      : "Whole source");

/** A quote. One click goes to its place in the source. */
export function QuoteRow({ q, className }: { q: Quote; className?: string }) {
  const p = useProject();
  const source = p.sources.find((s) => s.id === q.place.sourceId);
  const codes = [...new Map(q.codes.map((c) => [c.codeId, c])).values()];
  const cases = q.cases
    .map((id) => p.cases.find((c) => c.id === id)?.name)
    .filter((n) => n && n !== source?.name);
  const text = quoteText(q);
  return (
    <article className={cx("group relative border-b px-5 py-3 hover:bg-hover", className)}>
      <button
        type="button"
        className="block w-full max-w-[72ch] cursor-pointer text-left font-serif text-[15px] leading-[1.5] whitespace-pre-line"
        title="Show in the text"
        onClick={() =>
          jump(
            q.place.sourceId,
            q.selectionId ? { id: q.selectionId } : { start: q.place.start, end: q.place.end },
          )
        }
      >
        <span className="line-clamp-6">{text}</span>
      </button>
      <div className="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-0.5 text-12 text-ink-2">
        <span>{placeName(q, source?.name)}</span>
        {cases.length > 0 && <span>{cases.join(", ")}</span>}
        {codes.map((c) => {
          const code = p.codes.find((x) => x.id === c.codeId);
          return code ? (
            <span key={c.codeId} className="flex items-center gap-1">
              <Thread colour={code.colour} size={11} />
              {code.name}
              {c.example && <Star size={11} weight="fill" aria-label="Typical example" />}
            </span>
          ) : null;
        })}
        {q.memos > 0 && <NotePencil size={13} aria-label="Has a memo" />}
      </div>
      {q.place.comment && (
        <p className="mt-1 max-w-[72ch] font-serif text-14 text-ink-2 italic">{q.place.comment}</p>
      )}
      <div className="absolute top-2 right-3 flex bg-hover opacity-0 focus-within:opacity-100 group-hover:opacity-100 has-data-popup-open:opacity-100">
        <WeighMenu place={q.place} />
        <IconButton
          label="Copy with its source"
          onClick={() => void copyText(`“${text}” (${placeName(q, source?.name)})`)}
        >
          <Copy size={14} />
        </IconButton>
      </div>
    </article>
  );
}
