// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { UseQueryResult } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { Button, DropMenu, Fault, Spinner } from "@/components/ui";
import { saveReport } from "@/lib/actions";
import { asError, type Code, type Wanted } from "@/lib/ipc";

export const Panel = ({ children }: { children: ReactNode }) => (
  <aside
    aria-label="Settings of this analysis"
    className="flex w-[256px] shrink-0 flex-col gap-3 overflow-auto border-r bg-panel p-3"
  >
    {children}
  </aside>
);

export const Head = ({
  title,
  note,
  children,
}: {
  title: string;
  note?: ReactNode;
  children?: ReactNode;
}) => (
  <header className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1.5 border-b px-5 py-2.5">
    <div className="min-w-[220px] flex-1">
      <h1 className="font-serif text-17">{title}</h1>
      {note && <p className="text-12 text-pretty text-ink-2">{note}</p>}
    </div>
    {children}
  </header>
);

export const SaveAs = ({ wanted, name, disabled }: { wanted: Wanted; name: string; disabled?: boolean }) => (
  <DropMenu
    align="end"
    trigger={<Button disabled={disabled}>Save as…</Button>}
    items={[
      { label: "Excel workbook", run: () => void saveReport(wanted, name, "xlsx") },
      { label: "CSV", run: () => void saveReport(wanted, name, "csv") },
      { label: "Word document", run: () => void saveReport(wanted, name, "docx") },
    ]}
  />
);

export function Result<T>({ q, children }: { q: UseQueryResult<T>; children: (d: T) => ReactNode }) {
  if (q.error)
    return (
      <div className="p-5">
        <Fault
          error={asError(q.error)}
          action={<Button onClick={() => void q.refetch()}>Try again</Button>}
        />
      </div>
    );
  if (!q.data)
    return (
      <div className="grid flex-1 place-items-center">
        <Spinner size={18} />
      </div>
    );
  return children(q.data);
}

/** Undyed shading: more charcoal for a larger number. It stops where numbers would be hard to read. */
export const shade = (v: number, max: number): React.CSSProperties =>
  v && max
    ? {
        background: `color-mix(in oklab, var(--thread) calc(${(0.08 + 0.92 * (v / max)).toFixed(3)} * var(--shade)), var(--sheet))`,
      }
    : { color: "var(--ink-3)" };

/** Codes chosen for a table: the user's own choice, or the used ones. */
export const useful = (codes: Code[], counts: Record<string, number>, chosen: string[]) =>
  chosen.length ? chosen : codes.filter((c) => c.codable && counts[c.id]).map((c) => c.id);
