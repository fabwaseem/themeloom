// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Scales } from "@phosphor-icons/react";
import { DropMenu, type Item, Tip } from "@/components/ui";
import { run, useProject } from "@/lib/actions";
import { short } from "@/lib/format";
import type { Changed, Place, Stance } from "@/lib/ipc";
import { go } from "@/lib/store";

export const STANCES: { value: Stance; label: string; short: string; key: string }[] = [
  { value: "for", label: "Supports it", short: "Supports", key: "F" },
  { value: "against", label: "Speaks against it", short: "Against", key: "A" },
  { value: "aside", label: "Set aside", short: "Set aside", key: "S" },
];
const TOLD = { for: "Weighed as support.", against: "Weighed as speaking against it.", aside: "Set aside." };

export const weigh = (findingId: string, places: Place[], stance: Stance | null): Promise<Changed | null> =>
  run({ op: "weigh", findingId, places, stance }, stance ? TOLD[stance] : "Taken out of the finding.");

function useItems(place: Place): Item[] {
  const p = useProject();
  return [
    ...p.findings.map((f) => {
      const now = p.evidence.find((e) => e.findingId === f.id && e.selectionId === place.id);
      return {
        label: short(f.claim, 44),
        items: [
          ...STANCES.map((s) => ({
            label: s.label,
            checked: now?.stance === s.value,
            run: (): void => void weigh(f.id, [place], s.value),
          })),
          null,
          now && { label: "Take out", run: (): void => void weigh(f.id, [place], null) },
        ],
      };
    }),
    null,
    {
      label: "New finding with this quote",
      run: async () => {
        const c = await newFinding();
        if (c?.id) await weigh(c.id, [place], "for");
      },
    },
  ];
}

export async function newFinding(): Promise<Changed | null> {
  const c = await run({
    op: "saveFinding",
    finding: {
      id: "",
      claim: "New finding",
      reading: "",
      sort: 0,
      created: "",
      modified: "",
      createdBy: null,
      rests: [],
    },
  });
  if (c?.id) go("findings", { desk: "findings", findingId: c.id });
  return c;
}

export function WeighMenu({ place }: { place: Place }) {
  const items = useItems(place);
  return (
    <Tip label="Use for a finding">
      <span>
        <DropMenu
          align="end"
          trigger={
            <button type="button" aria-label="Use for a finding" className="btn btn-plain btn-icon">
              <Scales size={15} />
            </button>
          }
          items={items}
        />
      </span>
    </Tip>
  );
}

/** Findings that use a passage, in the side panel of the reading view. */
export function FindingLinks({ place }: { place: Place }) {
  const p = useProject();
  const list = p.evidence.filter((e) => e.selectionId === place.id);
  return (
    <section>
      <div className="flex items-center">
        <h2 className="flex-1">Findings</h2>
        <WeighMenu place={place} />
      </div>
      {list.map((e) => (
        <button
          key={e.id}
          type="button"
          className="row w-full flex-col !items-start px-1.5 py-1 text-left"
          onClick={() => go("findings", { desk: "findings", findingId: e.findingId })}
        >
          <span className="line-clamp-2 font-serif text-14 leading-[1.35]">
            {p.findings.find((f) => f.id === e.findingId)?.claim}
          </span>
          <span className="text-12 text-ink-2">{STANCES.find((s) => s.value === e.stance)?.label}</span>
        </button>
      ))}
    </section>
  );
}
