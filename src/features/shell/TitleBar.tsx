// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown, GearSix, MagnifyingGlass } from "@phosphor-icons/react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { cx, DropMenu } from "@/components/ui";
import { exportProject, leaveProject, saveReport, useProject } from "@/lib/actions";
import { keysFor, MAC } from "@/lib/platform";
import { go, show, useUi, type View } from "@/lib/store";

/** The maximise button is covered by a small system window, which reports its state here. */
function useMaximize() {
  const [maximized, setMaximized] = useState(false);
  const [state, setState] = useState("idle");
  useEffect(() => {
    const w = getCurrentWindow();
    const read = () => void w.isMaximized().then(setMaximized);
    read();
    const stops = [w.onResized(read), listen<string>("maximize-button", (e) => setState(e.payload))];
    return () => {
      for (const s of stops) void s.then((f) => f());
    };
  }, []);
  return { maximized, state };
}

export const VIEWS: { view: View; label: string }[] = [
  { view: "read", label: "Read" },
  { view: "codebook", label: "Codebook" },
  { view: "quotes", label: "Quotes" },
  { view: "cases", label: "Cases" },
  { view: "memos", label: "Memos" },
  { view: "analysis", label: "Analysis" },
  { view: "themes", label: "Themes" },
  { view: "findings", label: "Findings" },
];

export const Mark = ({ size = 16 }: { size?: number }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    strokeWidth="1.7"
    aria-hidden
  >
    <path d="M3 1v8.2M3 12v3M8 1v2.6M8 6.4V15M13 1v8.2M13 12v3M1 5h5.6M9.4 5H15M1 10.6h.6M4.4 10.6h7.2M14.4 10.6h.6" />
  </svg>
);

function ProjectMenu() {
  const { project } = useProject();
  return (
    <DropMenu
      trigger={
        <button
          type="button"
          className="btn btn-plain max-w-[220px] min-w-[60px] shrink gap-1.5 font-semibold text-ink"
        >
          <span className="truncate">{project.name}</span>
          <CaretDown size={11} />
        </button>
      }
      items={[
        { label: "All projects", run: () => void leaveProject() },
        null,
        { label: "Export for other programs (.qdpx)…", run: () => void exportProject() },
        {
          label: "Save codebook as a document…",
          run: () => void saveReport({ kind: "codebook" }, `${project.name} codebook`),
        },
        { label: "Save an evidence pack…", run: () => show({ type: "pack" }) },
        { label: "Add a colleague's coding…", run: () => show({ type: "colleague" }) },
        { label: "Backups…", run: () => show({ type: "backups" }) },
        null,
        { label: "Project and coders…", run: () => show({ type: "settings", page: "project" }) },
        { label: "Settings…", keys: "Ctrl+,", run: () => show({ type: "settings" }) },
        { label: "Keyboard shortcuts", keys: "F1", run: () => show({ type: "shortcuts" }) },
      ]}
    />
  );
}

const button =
  "grid h-9 w-[46px] shrink-0 place-items-center text-ink-2 hover:bg-hover hover:text-ink active:bg-press -outline-offset-2";

function WindowButtons() {
  const w = getCurrentWindow();
  const { maximized, state } = useMaximize();
  return (
    <>
      <button type="button" aria-label="Minimize" className={button} onClick={() => void w.minimize()}>
        <svg width="10" height="10" aria-hidden>
          <path d="M0 5.5h10" stroke="currentColor" />
        </svg>
      </button>
      <button
        type="button"
        aria-label={maximized ? "Restore" : "Maximize"}
        className={cx(
          button,
          state === "hover" && "bg-hover text-ink",
          state === "pressed" && "bg-press text-ink",
        )}
        onClick={() => void w.toggleMaximize()}
      >
        <svg width="10" height="10" fill="none" stroke="currentColor" aria-hidden>
          {maximized ? <path d="M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z" /> : <path d="M.5.5h9v9h-9z" />}
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close"
        className={cx(button, "hover:bg-[#c42b1c] hover:text-white active:bg-[#a52418]")}
        onClick={() => void w.close()}
      >
        <svg width="10" height="10" stroke="currentColor" aria-hidden>
          <path d="M0 0l10 10M10 0L0 10" />
        </svg>
      </button>
    </>
  );
}

export function TitleBar({ open }: { open: boolean }) {
  const view = useUi((s) => s.view);
  return (
    <header
      data-tauri-drag-region
      className={cx(
        "weave flex h-9 shrink-0 items-center border-b border-line-2 bg-frame",
        // macOS draws its own three buttons over the left end.
        MAC ? "pl-[78px]" : "pl-3",
      )}
    >
      <span className="pointer-events-none mr-1">
        <Mark />
      </span>
      {open ? (
        <>
          <ProjectMenu />
          <nav aria-label="Views" className="ml-2 flex h-full shrink-0">
            {VIEWS.map((v, i) => (
              <button
                key={v.view}
                type="button"
                aria-current={view === v.view ? "page" : undefined}
                title={keysFor(`Ctrl+${i + 1}`)}
                className="h-full border-transparent border-x px-2 text-ink-2 -outline-offset-2 hover:text-ink aria-[current=page]:border-line-2 aria-[current=page]:bg-panel aria-[current=page]:font-semibold aria-[current=page]:text-ink min-[1100px]:px-3.5"
                onClick={() => go(v.view)}
              >
                {v.label}
              </button>
            ))}
          </nav>
        </>
      ) : (
        <span data-tauri-drag-region className="ml-1 font-semibold">
          Themeloom
        </span>
      )}
      <div data-tauri-drag-region className="h-full min-w-6 flex-1" />
      {!open && (
        <button type="button" className="btn btn-plain mr-1" onClick={() => show({ type: "settings" })}>
          <GearSix size={14} /> Settings
        </button>
      )}
      {open && (
        <button type="button" className="btn btn-plain mr-1" onClick={() => show({ type: "palette" })}>
          <MagnifyingGlass size={14} />
          <span className="sr-only min-[1100px]:not-sr-only">Go to anything</span>
          <span className="hidden text-11 text-ink-3 min-[1100px]:inline">{keysFor("Ctrl+K")}</span>
        </button>
      )}
      {!MAC && <WindowButtons />}
    </header>
  );
}
