// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { create } from "zustand";
import type { AppError, Checked, Place, Query, Selection } from "./ipc";

export type View = "read" | "codebook" | "quotes" | "cases" | "memos" | "analysis" | "themes" | "findings";
export type Tab = "matrix" | "together" | "words" | "find" | "growth" | "agreement";
export type Desk = "findings" | "draft" | "decisions";
export type Dialog =
  | { type: "palette" }
  | { type: "shortcuts" }
  | { type: "settings"; page?: string }
  | { type: "newProject" }
  | { type: "newText" }
  | { type: "names" }
  | { type: "speakers"; sourceId: string }
  | { type: "merge"; ids: string[] }
  | { type: "split"; id: string }
  | { type: "backups" }
  | { type: "reason" }
  | { type: "pack" }
  | { type: "colleague" }
  | { type: "attribute"; id: string | null }
  | {
      type: "confirm";
      title: string;
      text: string;
      yes: string;
      danger?: boolean;
      run: () => unknown;
    }
  | { type: "report"; title: string; lines: string[]; problems?: string[] };
export type Message = {
  id: number;
  text: string;
  undo?: boolean;
  reason?: boolean;
  path?: string;
  error?: AppError;
};
export type Job = { id: string; what: string; at: number | null };
/** Where the reading view should go. Text positions are code points. */
export type Jump = { sourceId: string; place?: Partial<Selection>; n: number };

type State = {
  view: View;
  tab: Tab;
  sourceId: string | null;
  /** The passage shown in the side panel. */
  selected: string | null;
  /** Text, area or time marked by hand and not coded yet. */
  current: Place | null;
  codeId: string | null;
  caseId: string | null;
  memoId: string | null;
  findingId: string | null;
  desk: Desk;
  /** The manuscript that was checked last, and where it came from. */
  draft: { checked: Checked; path: string | null } | null;
  jump: Jump | null;
  dialog: Dialog | null;
  message: Message | null;
  job: Job | null;
  /** The passage that waits for a code. */
  picking: { place: Place; at: { x: number; y: number }; typed: string } | null;
  /** Whose coding is shown. Empty for everybody. */
  who: string;
  query: Query;
  findTerm: string;
  inspector: boolean;
  /** The details while the window is narrow. They open when asked for, so the text keeps its room. */
  drawer: boolean;
  suggesting: boolean;
  panel: number;
  inspectorWidth: number;
  sourcesShare: number;
  folded: string[];
};

export const emptyQuery: Query = {
  any: [],
  all: [],
  none: [],
  near: [],
  nearBy: "line",
  nearWords: 10,
  subcodes: true,
  shared: false,
  text: "",
  examples: false,
  filter: { sources: [], groups: [], cases: [], users: [], attributes: [] },
};

const KEPT = [
  "view",
  "tab",
  "desk",
  "findingId",
  "sourceId",
  "inspector",
  "panel",
  "inspectorWidth",
  "sourcesShare",
  "folded",
] as const;
const start = {
  view: "read" as View,
  tab: "matrix" as Tab,
  sourceId: null,
  selected: null,
  current: null,
  codeId: null,
  caseId: null,
  memoId: null,
  findingId: null,
  desk: "findings" as Desk,
  draft: null,
  jump: null,
  picking: null,
  who: "",
  query: emptyQuery,
  findTerm: "",
  suggesting: false,
  folded: [],
};
export const useUi = create<State>()(() => ({
  ...start,
  dialog: null,
  message: null,
  job: null,
  inspector: true,
  drawer: false,
  panel: 264,
  inspectorWidth: 280,
  sourcesShare: 0.38,
}));

export const set = useUi.setState;
export const ui = useUi.getState;

let project: string | null = null;
/** Each project remembers where the user was. */
export function enter(id: string | null) {
  project = id;
  let kept = {};
  try {
    kept = JSON.parse(localStorage.getItem(`view:${id}`) ?? "{}");
  } catch {
    // A damaged entry only costs the remembered place.
  }
  set({ ...start, message: null, ...(id ? kept : {}) });
}
useUi.subscribe((s, old) => {
  if (project && KEPT.some((k) => s[k] !== old[k]))
    localStorage.setItem(`view:${project}`, JSON.stringify(Object.fromEntries(KEPT.map((k) => [k, s[k]]))));
});

let n = 0;
export const show = (dialog: Dialog) => set({ dialog });
export const dismiss = () => set({ dialog: null });
export const say = (text: string, more: Partial<Message> = {}) =>
  set({ message: { id: ++n, text, ...more } });
export const go = (view: View, more: Partial<State> = {}) => set({ view, picking: null, ...more });
export const jump = (sourceId: string, place?: Partial<Selection>) =>
  set({
    view: "read",
    sourceId,
    selected: place?.id || null,
    current: null,
    picking: null,
    jump: { sourceId, place, n: ++n },
  });
