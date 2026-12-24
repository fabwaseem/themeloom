// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Thread } from "@/components/ui";
import { useDrag } from "@/lib/drag";

/** What is being carried, beside the pointer. */
export function Ghost() {
  const { load, x, y, over } = useDrag();
  if (!load) return null;
  return (
    <div
      className="popup pointer-events-none fixed z-70 flex max-w-[260px] items-center gap-2 px-2 py-1"
      style={{ left: x + 12, top: y + 10, opacity: over ? 1 : 0.75 }}
    >
      {load.kind === "code" && <Thread colour={load.colour} />}
      <span className={load.kind === "passage" ? "truncate font-serif" : "truncate"}>{load.label}</span>
    </div>
  );
}
