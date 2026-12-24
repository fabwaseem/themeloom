// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** Every call to the Rust side, typed by hand to match `src-tauri/src/commands.rs`. */
import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";

export type AppError = {
  kind: "data" | "invalid" | "notFound" | "file" | "format" | "cancelled" | "network" | "vault";
  message: string;
  hint?: string | null;
  detail?: string | null;
};
export type Kind = "text" | "pdf" | "image" | "audio" | "video";
export type Target = {
  kind: "project" | "source" | "selection" | "coding" | "code" | "case" | "set" | "memo";
  id: string;
};
export type Project = {
  id: string;
  name: string;
  description: string;
  created: string;
  modified: string;
  userId: string;
  sample: boolean;
};
export type User = { id: string; name: string; initials: string };
export type Source = {
  id: string;
  kind: Kind;
  name: string;
  description: string;
  file: string | null;
  originalName: string | null;
  created: string;
  modified: string;
  createdBy: string | null;
  sort: number;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  pages: number | null;
};
export type SourceCard = Source & {
  words: number;
  rev: number | null;
  codings: number;
  coders: string[];
  missing: boolean;
};
export type Page = { page: number; start: number; end: number; w: number; h: number };
export type Sync = { id: string; pos: number; ms: number };
export type Mark = { start: number; end: number; kind: string };
export type Code = {
  id: string;
  parentId: string | null;
  sort: number;
  name: string;
  colour: string;
  definition: string;
  useWhen: string;
  avoidWhen: string;
  codable: boolean;
  key: string | null;
  created: string;
};
/** Positions count code points from 0. The end is not included. */
export type Selection = {
  id: string;
  sourceId: string;
  start: number | null;
  end: number | null;
  page: number | null;
  x1: number | null;
  y1: number | null;
  x2: number | null;
  y2: number | null;
  t1: number | null;
  t2: number | null;
  name: string;
  comment: string;
  created: string;
  createdBy: string | null;
};
export type Place = Partial<Selection> & { sourceId: string };
export type Coding = {
  id: string;
  selectionId: string;
  codeId: string;
  userId: string | null;
  created: string;
  example: boolean;
};
export type Memo = {
  id: string;
  title: string;
  body: string;
  created: string;
  modified: string;
  createdBy: string | null;
  links: Target[];
};
export type Case = { id: string; name: string; description: string; sort: number };
export type CaseLink = { id: string; caseId: string; sourceId: string; selectionId: string | null };
export type AttributeType = "Text" | "Integer" | "Float" | "Boolean" | "Date" | "DateTime";
export type Attribute = { id: string; name: string; type: AttributeType; description: string; sort: number };
export type Value = { attributeId: string; targetKind: string; targetId: string; value: string };
export type CodeSet = {
  id: string;
  name: string;
  description: string;
  kind: "theme" | "group";
  sort: number;
  members: Target[];
};
/** A claim the study makes, with the codes and themes it rests on. */
export type Finding = {
  id: string;
  claim: string;
  reading: string;
  sort: number;
  created: string;
  modified: string;
  createdBy: string | null;
  rests: Target[];
};
export type Stance = "for" | "against" | "aside";
export type Evidence = {
  id: string;
  findingId: string;
  selectionId: string;
  stance: Stance;
  note: string;
  /** The words when the passage was weighed. */
  words: string;
  created: string;
  createdBy: string | null;
};
export type Entry = {
  seq: number;
  at: string;
  user: string;
  kind: "code" | "coding" | "theme" | "finding" | "text" | "source" | "case" | "memo" | "project";
  what: string;
  was: string;
  now: string;
  reason: string;
  undone: boolean;
  about: string[];
};
export type History = { undo: string | null; redo: string | null };
export type ProjectView = {
  id: string;
  project: Project;
  users: User[];
  sources: SourceCard[];
  codes: Code[];
  counts: Record<string, number>;
  memos: Memo[];
  cases: Case[];
  caseLinks: CaseLink[];
  attributes: Attribute[];
  values: Value[];
  sets: CodeSet[];
  findings: Finding[];
  evidence: Evidence[];
  diagrams: boolean;
  history: History;
};
export type SourceView = {
  source: Source;
  text: string | null;
  rev: number;
  pages: Page[];
  sync: Sync[];
  marks: Mark[];
  selections: Selection[];
  codings: Coding[];
};

export type AttributeTest = { attribute: string; op: string; value: string };
export type Filter = {
  sources: string[];
  groups: string[];
  cases: string[];
  users: string[];
  attributes: AttributeTest[];
};
export type Query = {
  any: string[];
  all: string[];
  none: string[];
  near: string[];
  nearBy: "line" | "words" | "source";
  nearWords: number;
  subcodes: boolean;
  shared: boolean;
  text: string;
  examples: boolean;
  filter: Filter;
};
export type QuoteCode = { codingId: string; codeId: string; userId: string | null; example: boolean };
export type Quote = {
  selectionId: string;
  place: Selection;
  text: string;
  line: number | null;
  timeMs: number | null;
  codes: QuoteCode[];
  cases: string[];
  memos: number;
};
export type MatrixQuery = {
  codes: string[];
  by: string;
  measure: "quotes" | "words" | "sources";
  subcodes: boolean;
  filter: Filter;
};
export type Matrix = {
  columns: { id: string; name: string }[];
  rows: { codeId: string; cells: number[]; total: number }[];
};
export type Together = { counts: number[][]; share: number[][] };
export type WordQuery = {
  codes: string[];
  subcodes: boolean;
  filter: Filter;
  minLength: number;
  languages: string[];
  ignore: string[];
  skipSpeakers: boolean;
  numbers: boolean;
  limit: number;
};
export type Words = {
  total: number;
  different: number;
  rows: { word: string; count: number; sources: number }[];
};
export type FindQuery = {
  term: string;
  wholeWord: boolean;
  matchCase: boolean;
  codes: string[];
  subcodes: boolean;
  filter: Filter;
  limit: number;
};
export type Hit = {
  sourceId: string;
  start: number;
  end: number;
  line: number;
  left: string;
  hit: string;
  right: string;
};
export type Found = { total: number; hits: Hit[] };
export type Agreement = {
  both: number;
  onlyA: number;
  onlyB: number;
  neither: number;
  n: number;
  observed: number;
  chance: number;
  kappa: number | null;
};
export type AgreementQuery = {
  a: string;
  b: string;
  codes: string[];
  unit: "character" | "sentence" | "line";
  subcodes: boolean;
  bothOnly: boolean;
  filter: Filter;
};
export type Comparison = {
  rows: { codeId: string; all: Agreement; sources: { sourceId: string; result: Agreement }[] }[];
  pooled: Agreement;
  meanKappa: number | null;
  sources: string[];
  skipped: string[];
  /** Without text, so compared by themselves and not part of the sums. */
  apart: string[];
};
export type Weighed = {
  evidence: Evidence;
  quote: Quote;
  changed: boolean;
  coded: { codeId: string; by: string; at: string; earlier: { at: string; user: string; was: string }[] }[];
};
export type Story = {
  finding: Finding;
  weighed: Weighed[];
  waiting: Quote[];
  casesFor: string[];
  casesAgainst: string[];
  silent: string[];
  decisions: Entry[];
};
export type FindingCard = {
  finding: Finding;
  supports: number;
  against: number;
  aside: number;
  waiting: number;
  changed: number;
  casesFor: number;
  casesAgainst: number;
};
export type Growth = { sourceId: string; fresh: string[]; known: number; codings: number };
export type Flag = "meaning" | "person" | "interviewer" | "order" | "spliced";
export type DraftCheck = {
  start: number;
  end: number;
  text: string;
  block: boolean;
  verdict: "exact" | "changed" | "missing" | "term";
  off: number;
  pieces: { kind: "same" | "yours" | "theirs" | "added" | "gap"; text: string }[];
  places: Selection[];
  said: [string, string, string] | null;
  line: number | null;
  timeMs: number | null;
  cases: string[];
  speaker: string | null;
  named: string | null;
  flags: Flag[];
  times: number;
};
export type Checked = { name: string; text: string; words: number; checks: DraftCheck[] };
export type PackOptions = {
  findings: string[];
  context: boolean;
  aside: boolean;
  codebook: boolean;
  decisions: boolean;
  hideNames: boolean;
};
export type Wanted =
  | { kind: "findings" }
  | { kind: "decisions" }
  | { kind: "growth" }
  | { kind: "draft" }
  | { kind: "codebook" }
  | { kind: "quotes"; query: Query }
  | { kind: "matrix"; query: MatrixQuery }
  | { kind: "together"; codes: string[]; subcodes: boolean; filter: Filter }
  | { kind: "words"; query: WordQuery }
  | { kind: "find"; query: FindQuery }
  | { kind: "agreement"; query: AgreementQuery }
  | { kind: "memos" }
  | { kind: "cases" };

export type Assist = {
  on: boolean;
  provider: "ollama" | "openai" | "anthropic";
  ollamaModel: string;
  openaiUrl: string;
  openaiModel: string;
  anthropicModel: string;
  agreed: string;
};
export type Settings = {
  theme: "system" | "light" | "dark";
  textSize: number;
  column: "narrow" | "medium" | "wide";
  tint: boolean;
  lineNumbers: boolean;
  coder: string;
  stopLanguages: string[];
  ignoredWords: string[];
  assist: Assist;
  checkUpdates: boolean;
  lastProject: string | null;
};
export type Info = {
  version: string;
  dataDir: string;
  settings: Settings;
  updates: boolean;
  open: string | null;
  dyes: [string, string][];
};
export type Card = {
  id: string;
  name: string;
  description: string;
  modified: string;
  sample: boolean;
  sources: number;
  codes: number;
  codings: number;
  threads: string[];
  problem: string | null;
};
export type Backup = { id: string; when: string; sources: number; codings: number };
export type ExchangeReport = {
  origin: string;
  sources: number;
  codes: number;
  codings: number;
  memos: number;
  cases: number;
  notes: string[];
};
export type Imported = {
  ids: string[];
  notes: string[];
  problems: { file: string; message: string; hint: string | null }[];
};
export type Suggestion = {
  start: number;
  end: number;
  text: string;
  codeId: string | null;
  newCode: string | null;
  reason: string;
};
export type Suggested = { list: Suggestion[]; refused: number; model: string };
export type Ask = { sourceId: string; start: number; end: number; codes: string[]; newCodes: boolean };
export type Change = { from: number; to: number; insert: string };
export type Swap = { find: string; replace: string };

export type Op =
  | { op: "updateProject"; name: string; description: string }
  | { op: "setCoder"; userId: string }
  | { op: "saveUser"; user: User }
  | { op: "deleteUser"; userId: string }
  | { op: "createCode"; name: string; parentId: string | null; colour: string | null }
  | { op: "updateCode"; code: Code }
  | { op: "moveCode"; id: string; parentId: string | null; before: string | null }
  | { op: "sortCodes"; parentId: string | null }
  | { op: "mergeCodes"; from: string[]; into: string }
  | { op: "splitCode"; id: string; name: string; codingIds: string[]; keep: boolean; under: boolean }
  | { op: "deleteCodes"; ids: string[] }
  | { op: "setKey"; id: string; key: string | null }
  | { op: "addCodings"; place: Place; codeIds: string[]; newCode: string | null; newParent: string | null }
  | { op: "removeCodings"; ids: string[] }
  | { op: "recode"; ids: string[]; codeId: string }
  | { op: "resizeSelection"; place: Selection }
  | { op: "setExample"; codingId: string; on: boolean }
  | { op: "setComment"; selectionId: string; comment: string }
  | { op: "editText"; sourceId: string; changes: Change[] }
  | { op: "addText"; sourceId: string }
  | { op: "addSync"; sourceId: string; pos: number; ms: number }
  | { op: "removeSync"; ids: string[] }
  | { op: "updateSource"; id: string; name: string; description: string }
  | { op: "orderSources"; ids: string[] }
  | { op: "deleteSources"; ids: string[] }
  | { op: "replaceNames"; swaps: Swap[]; sourceIds: string[]; wholeWord: boolean; matchCase: boolean }
  | { op: "saveMemo"; memo: Memo; place?: Place }
  | { op: "deleteMemos"; ids: string[] }
  | { op: "saveCase"; case: Case }
  | { op: "deleteCases"; ids: string[] }
  | { op: "linkCase"; caseId: string; sourceId: string; place: Place | null }
  | { op: "unlinkCase"; ids: string[] }
  | { op: "assignSpeakers"; sourceId: string; speakers: { name: string; caseId: string | null }[] }
  | { op: "saveAttribute"; attribute: Attribute }
  | { op: "deleteAttribute"; id: string }
  | { op: "setValue"; value: Value }
  | { op: "saveSet"; set: CodeSet }
  | { op: "deleteSets"; ids: string[] }
  | { op: "setMember"; setId: string; member: Target; on: boolean }
  | { op: "saveFinding"; finding: Finding }
  | { op: "deleteFindings"; ids: string[] }
  | { op: "orderFindings"; ids: string[] }
  | { op: "weigh"; findingId: string; places: Place[]; stance: Stance | null }
  | { op: "saveEvidence"; id: string; note: string }
  | { op: "acceptWords"; id: string };
export type Changed = { id: string | null; ids: string[]; count: number; label: string; history: History };

export type Progress = { at: number | null; what: string };
export type Tick = (p: Progress) => void;

const call = <T>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);
const long = <T>(cmd: string, args: Record<string, unknown>, job: string, tick: Tick) => {
  const events = new Channel<Progress>();
  events.onmessage = tick;
  return invoke<T>(cmd, { ...args, job, events });
};

export const api = {
  info: () => call<Info>("app_info"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  openPage: (page: "ollama" | "refi" | "maker" | "source" | "licence" | "notices") =>
    call<void>("open_page", { page }),
  showDataFolder: () => call<void>("show_data_folder"),
  showFile: (path: string) => call<void>("show_file", { path }),
  checkUpdate: () => call<{ version: string; notes: string | null } | null>("check_update"),
  installUpdate: () => call<void>("install_update"),
  pickFiles: (kind: string, many = false) => call<string[]>("pick_files", { kind, many }),
  pickSave: (kind: string, name: string) => call<string | null>("pick_save", { kind, name }),
  cancel: (job: string) => call<void>("cancel", { job }),

  library: () => call<{ projects: Card[]; removed: Card[] }>("library"),
  createProject: (name: string, description: string, coder: string) =>
    call<string>("create_project", { name, description, coder }),
  createSample: (job: string, tick: Tick) => long<string>("create_sample", {}, job, tick),
  openProject: (id: string) => call<void>("open_project", { id }),
  closeProject: () => call<void>("close_project"),
  removeProject: (id: string) => call<void>("remove_project", { id }),
  restoreProject: (id: string) => call<void>("restore_project", { id }),
  deleteRemoved: (id: string) => call<void>("delete_removed", { id }),
  backups: () => call<Backup[]>("list_backups"),
  makeBackup: () => call<void>("make_backup"),
  restoreBackup: (id: string) => call<void>("restore_backup", { id }),

  importProject: (path: string, job: string, tick: Tick) =>
    long<{ id: string; report: ExchangeReport }>("import_project", { path }, job, tick),
  exportProject: (path: string, job: string, tick: Tick) =>
    long<ExchangeReport>("export_project", { path }, job, tick),
  exportEverything: (path: string, job: string, tick: Tick) =>
    long<number>("export_everything", { path }, job, tick),
  exportCodebook: (path: string) => call<void>("export_codebook", { path }),
  importCodebook: (path: string) => call<number>("import_codebook", { path }),
  mergeProject: (path: string) => call<{ added: number; notes: string[] }>("merge_project", { path }),

  project: () => call<ProjectView>("project_view"),
  source: (id: string) => call<SourceView>("source_view", { id }),
  mutate: (op: Op) => call<Changed>("mutate", { op }),
  undo: () => call<string | null>("undo"),
  redo: () => call<string | null>("redo"),

  importSources: (paths: string[], job: string, tick: Tick) =>
    long<Imported>("import_sources", { paths }, job, tick),
  addText: (name: string, text: string) => call<string>("add_text", { name, text }),
  attachTranscript: (id: string, path: string) => call<string[]>("attach_transcript", { id, path }),
  relink: (id: string, path: string, job: string, tick: Tick) =>
    long<void>("relink", { id, path }, job, tick),
  peaks: (id: string) => call<ArrayBuffer>("peaks", { id }),
  setDuration: (id: string, ms: number) => call<void>("set_duration", { id, ms }),
  pdfLayout: (id: string) => call<ArrayBuffer>("pdf_layout", { id }),
  speakers: (id: string) => call<{ name: string; turns: number }[]>("speakers", { id }),
  previewNames: (swaps: Swap[], sourceIds: string[], wholeWord: boolean, matchCase: boolean) =>
    call<Found>("preview_names", { swaps, sourceIds, wholeWord, matchCase }),

  retrieve: (query: Query) => call<Quote[]>("retrieve", { query }),
  quotesOf: (ids: string[]) => call<Quote[]>("quotes_of", { ids }),
  matrix: (query: MatrixQuery) => call<Matrix>("matrix", { query }),
  together: (codes: string[], subcodes: boolean, filter: Filter) =>
    call<Together>("together", { codes, subcodes, filter }),
  words: (query: WordQuery) => call<Words>("word_counts", { query }),
  find: (query: FindQuery) => call<Found>("find", { query }),
  compare: (query: AgreementQuery) => call<Comparison>("compare", { query }),
  findingCards: () => call<FindingCard[]>("finding_cards"),
  story: (id: string) => call<Story>("story", { id }),
  growth: () => call<Growth[]>("growth"),
  studyNumbers: () => call<[string, string][]>("study_numbers"),
  journal: (about?: string) => call<Entry[]>("journal", { about: about ?? null }),
  giveReason: (seq: number, reason: string) => call<void>("give_reason", { seq, reason }),
  checkDraft: (from: { path: string } | { text: string }, job: string, tick: Tick) =>
    long<Checked>("check_draft", from, job, tick),
  rightWords: (places: Selection[]) => call<string>("right_words", { places }),
  savePack: (options: PackOptions, path: string) => call<void>("save_pack", { options, path }),
  saveReport: (wanted: Wanted, path: string) => call<void>("save_report", { wanted, path }),

  setKey: (provider: string, key: string) => call<void>("set_key", { provider, key }),
  hasKey: (provider: string) => call<boolean>("has_key", { provider }),
  ollamaModels: () => call<string[]>("ollama_models"),
  suggest: (ask: Ask, job: string, tick: Tick) => long<Suggested>("suggest", { ask }, job, tick),
};

/** The address of the app's own files, which is written differently on each system. */
const LOOM = convertFileSrc("", "loom");
/** The file name makes the address new when another file was chosen for a source. */
export const fileUrl = (s: { id: string; file: string | null }) =>
  `${LOOM}file/${s.id}?v=${encodeURIComponent(s.file ?? "")}`;
export const pageUrl = (id: string, page: number, width: number) =>
  `${LOOM}page/${id}/${page}?w=${Math.round(width)}`;

export const asError = (e: unknown): AppError =>
  typeof e === "object" && e !== null && "message" in e
    ? (e as AppError)
    : { kind: "data", message: String(e) };
