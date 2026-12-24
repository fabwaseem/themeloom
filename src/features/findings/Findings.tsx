// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Button, Tabs } from "@/components/ui";
import { type Desk, set, show, useUi } from "@/lib/store";
import { Claims } from "./Claims";
import { Decisions } from "./Decisions";
import { DraftCheck } from "./DraftCheck";

const DESKS: { value: Desk; label: string }[] = [
  { value: "findings", label: "Findings and evidence" },
  { value: "draft", label: "Check a manuscript" },
  { value: "decisions", label: "Decisions" },
];
const VIEWS = { findings: Claims, draft: DraftCheck, decisions: Decisions };

export default function Findings() {
  const desk = useUi((s) => s.desk);
  const View = VIEWS[desk] ?? Claims;
  return (
    <div className="flex min-w-0 flex-1 flex-col bg-sheet">
      <div className="flex h-9 shrink-0 items-center border-b bg-panel pr-2 pl-1">
        <Tabs label="Findings" value={desk} options={DESKS} onChange={(d) => set({ desk: d })} />
        <Button className="ml-auto" onClick={() => show({ type: "pack" })}>
          Evidence pack…
        </Button>
      </div>
      <div className="flex min-h-0 flex-1">
        <View />
      </div>
    </div>
  );
}
