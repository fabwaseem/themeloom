// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Tabs } from "@/components/ui";
import { set, type Tab, useUi } from "@/lib/store";
import { Agreement } from "./Agreement";
import { Find } from "./Find";
import { Growth } from "./Growth";
import { Matrix } from "./Matrix";
import { Together } from "./Together";
import { Words } from "./Words";

const TABS: { value: Tab; label: string }[] = [
  { value: "matrix", label: "Codes by case" },
  { value: "together", label: "Codes together" },
  { value: "words", label: "Words" },
  { value: "find", label: "In context" },
  { value: "growth", label: "New codes" },
  { value: "agreement", label: "Agreement" },
];
const VIEWS = {
  matrix: Matrix,
  together: Together,
  words: Words,
  find: Find,
  growth: Growth,
  agreement: Agreement,
};

export default function Analysis() {
  const tab = useUi((s) => s.tab);
  const View = VIEWS[tab] ?? Matrix;
  return (
    <div className="flex min-w-0 flex-1 flex-col bg-sheet">
      <div className="h-9 shrink-0 border-b bg-panel px-1">
        <Tabs label="Kinds of analysis" value={tab} options={TABS} onChange={(t) => set({ tab: t })} />
      </div>
      <div className="flex min-h-0 flex-1">
        <View />
      </div>
    </div>
  );
}
