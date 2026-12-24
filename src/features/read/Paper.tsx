// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useEffect, useState } from "react";
import { createPortal, flushSync } from "react-dom";
import { Units } from "@/lib/anchor";
import type { SourceView } from "@/lib/ipc";
import type { Passage } from "./passages";

/** The text with the names of its codes in the margin. It exists only while printing. */
export function Paper({
  data,
  passages,
  project,
}: {
  data: SourceView;
  passages: Passage[];
  project: string;
}) {
  const [on, setOn] = useState(false);
  useEffect(() => {
    const before = () => flushSync(() => setOn(true));
    const after = () => setOn(false);
    window.addEventListener("beforeprint", before);
    window.addEventListener("afterprint", after);
    return () => {
      window.removeEventListener("beforeprint", before);
      window.removeEventListener("afterprint", after);
    };
  }, []);
  if (!on) return null;
  const u = new Units(data.text ?? "");
  let at = 0;
  const lines = (data.text ?? "").split("\n").map((text) => {
    const from = at;
    at += text.length + 1;
    const start = u.toPoint(from);
    const end = u.toPoint(from + text.length);
    const here = passages.filter(
      (p) => p.sel.start !== null && (p.sel.start ?? 0) < end && (p.sel.end ?? 0) > start,
    );
    const edges = new Set([start, end]);
    for (const p of here)
      for (const x of [p.sel.start, p.sel.end]) if (x !== null && x > start && x < end) edges.add(x);
    const cuts = [...edges].sort((a, b) => a - b);
    return {
      key: from,
      runs: cuts.slice(0, -1).map((a, i) => ({
        text: u.slice(a, cuts[i + 1] as number),
        coded: here.some((p) => (p.sel.start ?? 0) <= a && (p.sel.end ?? 0) > a),
      })),
      codes: [
        ...new Set(
          here
            .filter((p) => (p.sel.start ?? 0) >= start || from === 0)
            .flatMap((p) => p.codes.map((c) => c.code)),
        ),
      ],
    };
  });
  return createPortal(
    <div className="paper">
      <h1 style={{ fontSize: "17pt" }}>{data.source.name}</h1>
      <p style={{ fontSize: "9pt", marginBottom: "14pt" }}>{project}</p>
      {data.text === null && <p>This source has no text to print.</p>}
      {lines.map((l) => (
        <div
          key={l.key}
          style={{
            display: "grid",
            gridTemplateColumns: "1fr 44mm",
            gap: "8mm",
            marginBottom: "5pt",
            breakInside: "avoid",
          }}
        >
          <p>
            {l.runs.map((r, i) => (
              <span
                // biome-ignore lint/suspicious/noArrayIndexKey: printed once
                key={i}
                style={
                  r.coded
                    ? { textDecoration: "underline", textDecorationColor: "#888", textUnderlineOffset: "2pt" }
                    : undefined
                }
              >
                {r.text}
              </span>
            ))}
          </p>
          <ul style={{ font: "8pt/1.35 var(--sans)" }}>
            {l.codes.map((c) => (
              <li
                key={c.id}
                style={{ borderLeft: `2pt solid ${c.colour}`, paddingLeft: "4pt", marginBottom: "2pt" }}
              >
                {c.name}
              </li>
            ))}
          </ul>
        </div>
      ))}
    </div>,
    document.body,
  );
}
