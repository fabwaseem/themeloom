// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { lazy, Suspense, useEffect, useState } from "react";
import { Fault, Spinner } from "@/components/ui";
import {
  addSources,
  exportProject,
  fail,
  history,
  importProject,
  projectNow,
  ready,
  settle,
  useInfo,
  useProject,
} from "@/lib/actions";
import { api, asError, type Info } from "@/lib/ipc";
import { mod } from "@/lib/platform";
import { go, say, set, show, ui, useUi } from "@/lib/store";
import { Dialogs } from "./Dialogs";
import { Ghost } from "./Ghost";
import { ErrorStrip, StatusBar } from "./StatusBar";
import { TitleBar, VIEWS } from "./TitleBar";

const Home = lazy(() => import("../home/Home"));
const Read = lazy(() => import("../read/Read"));
const Codebook = lazy(() => import("../codes/Codebook"));
const Quotes = lazy(() => import("../quotes/Quotes"));
const Cases = lazy(() => import("../cases/Cases"));
const Memos = lazy(() => import("../memos/Memos"));
const Analysis = lazy(() => import("../analysis/Analysis"));
const Themes = lazy(() => import("../themes/Themes"));
const Findings = lazy(() => import("../findings/Findings"));
const PAGES = {
  read: Read,
  codebook: Codebook,
  quotes: Quotes,
  cases: Cases,
  memos: Memos,
  analysis: Analysis,
  themes: Themes,
  findings: Findings,
};

function useTheme(theme: Info["settings"]["theme"], size: number) {
  useEffect(() => {
    const m = matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && m.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    m.addEventListener("change", apply);
    return () => m.removeEventListener("change", apply);
  }, [theme]);
  useEffect(() => document.documentElement.style.setProperty("--reading", `${size}px`), [size]);
}

/** Paper is laid out by the reading view. The other views are saved as documents. */
export function print() {
  if (ui().view === "read" && ui().sourceId) window.print();
  else say("Open a text to print it with its codes. For other views, use Save as and print the document.");
}

/** Text fields keep their own undo and their own typing. */
export const inField = (t: EventTarget | null) =>
  t instanceof HTMLElement && !!t.closest("input:not([type=checkbox]):not([type=radio]), textarea, select");

function useKeys(open: boolean) {
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase();
      const ctrl = mod(e) && !e.altKey;
      const act = (f: () => void) => {
        e.preventDefault();
        f();
      };
      if (e.key === "F5" || (ctrl && (key === "r" || key === "g"))) return e.preventDefault();
      if (e.key === "F1") return act(() => show({ type: "shortcuts" }));
      if (ctrl && key === ",") return act(() => show({ type: "settings" }));
      if (!open) {
        if (ctrl && key === "p") e.preventDefault();
        return;
      }
      if (ctrl && key === "k") return act(() => show({ type: "palette" }));
      if (ui().dialog) return;
      if (ctrl && key === "o") return act(() => void addSources());
      if (ctrl && key === "b") return act(() => set((s) => ({ panel: -s.panel })));
      if (ctrl && key === "p") return act(print);
      if (ctrl && !e.shiftKey && key >= "1" && key <= "8")
        return act(() => go((VIEWS[+key - 1] as (typeof VIEWS)[0]).view));
      if (inField(e.target)) return;
      if (ctrl && key === "z") return act(() => void history(e.shiftKey ? "redo" : "undo"));
      if (ctrl && key === "y") return act(() => void history("redo"));
      if (ctrl && key === "s")
        return act(
          () =>
            void settle().then(() =>
              set({ message: { id: Date.now(), text: "Everything is already saved." } }),
            ),
        );
      if (ctrl && e.shiftKey && key === "e") return act(() => void exportProject());
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [open]);
}

function useDrops(open: boolean) {
  const [over, setOver] = useState(false);
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload: p }) => {
      if (p.type === "enter") setOver(p.paths.length > 0);
      if (p.type === "leave") setOver(false);
      if (p.type !== "drop") return;
      setOver(false);
      const qdpx = p.paths.find((x) => /\.qdpx$/i.test(x));
      if (qdpx && !open) void importProject(qdpx);
      else if (qdpx) show({ type: "colleague" });
      else if (open && p.paths.length) void addSources(p.paths);
    });
    return () => void stop.then((f) => f());
  }, [open]);
  return over;
}

function Page() {
  const view = useUi((s) => s.view);
  const p = useProject();
  if (!p) return <Wait />;
  const View = PAGES[view] ?? Read;
  return <View />;
}
const Wait = () => (
  <div className="grid flex-1 place-items-center bg-sheet">
    <Spinner size={18} />
  </div>
);

function Main() {
  const info = useInfo();
  const open = !!info.open;
  useTheme(info.settings.theme, info.settings.textSize);
  useKeys(open);
  const over = useDrops(open);
  return (
    <div className="screen flex h-full flex-col">
      <TitleBar open={open && !!projectNow()} />
      <main className="relative flex min-h-0 flex-1">
        <Suspense fallback={<Wait />}>{open ? <Page /> : <Home />}</Suspense>
        {over && (
          <div className="pointer-events-none absolute inset-2 z-30 grid place-items-center rounded-[5px] border-2 border-thread border-dashed bg-sheet/90">
            <p className="font-serif text-22">
              {open ? "Drop files to add them as sources" : "Drop a .qdpx project to import it"}
            </p>
          </div>
        )}
      </main>
      <ErrorStrip />
      <StatusBar open={open && !!projectNow()} />
      <Dialogs open={open} />
      <Ghost />
    </div>
  );
}

/** Goes on where the user left off. */
let begun: Promise<void> | null = null;
async function begin() {
  const { open, settings } = await api.info();
  const id = open ?? settings.lastProject;
  if (!id) return;
  try {
    if (!open) await api.openProject(id);
    await ready(id);
  } catch (e) {
    fail(e);
  }
}

export function App() {
  const info = useQuery({
    queryKey: ["info"],
    queryFn: async () => {
      begun ??= begin();
      await begun;
      return api.info();
    },
  });
  const loaded = !info.isPending;
  useEffect(() => {
    // Shown only when there is something to see, so no white window flashes by.
    if (loaded) setTimeout(() => void getCurrentWindow().show(), 0);
  }, [loaded]);
  if (info.error)
    return (
      <div className="grid h-full place-items-center p-8">
        <Fault error={asError(info.error)} />
      </div>
    );
  return info.data ? <Main /> : null;
}
