// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown, X } from "@phosphor-icons/react";
import { useEffect } from "react";
import { Button, DropMenu, Fault, IconButton, Spinner } from "@/components/ui";
import { fail, history, run, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { api } from "@/lib/ipc";
import { set, show, useUi } from "@/lib/store";

/** Errors stay in their own strip until closed. They push the page and cover nothing. */
export function ErrorStrip() {
  const m = useUi((s) => s.message);
  if (!m?.error) return null;
  return (
    <div className="flex max-h-[40vh] shrink-0 items-start gap-2 overflow-auto border-t bg-panel p-2">
      <div className="min-w-0 flex-1">
        <Fault error={m.error} />
      </div>
      <IconButton label="Close message" onClick={() => set({ message: null })}>
        <X size={14} />
      </IconButton>
    </div>
  );
}

function Doing() {
  const job = useUi((s) => s.job);
  if (!job) return null;
  return (
    <div className="flex min-w-0 items-center gap-2">
      <Spinner size={13} />
      <span className="truncate">{job.what}</span>
      {job.at !== null && (
        <span className="h-1.5 w-28 shrink-0 overflow-hidden rounded-[2px] bg-press">
          <span className="block h-full bg-thread" style={{ width: `${job.at * 100}%` }} />
        </span>
      )}
      <Button look="plain" className="h-6" onClick={() => void api.cancel(job.id)}>
        Cancel
      </Button>
    </div>
  );
}

function Told() {
  const m = useUi((s) => s.message);
  const job = useUi((s) => s.job);
  useEffect(() => {
    if (!m || m.error) return;
    const t = setTimeout(
      () => set((s) => (s.message?.id === m.id ? { message: null } : {})),
      m.path ? 20000 : 9000,
    );
    return () => clearTimeout(t);
  }, [m]);
  if (!m || m.error || job) return null;
  return (
    <div className="flex min-w-0 items-center gap-1">
      <span className="truncate">{m.text}</span>
      {m.undo && (
        <Button look="plain" className="h-6 text-ink underline" onClick={() => void history("undo")}>
          Undo
        </Button>
      )}
      {m.reason && (
        <Button look="plain" className="h-6 text-ink underline" onClick={() => show({ type: "reason" })}>
          Add a reason
        </Button>
      )}
      {m.path && (
        <Button
          look="plain"
          className="h-6 text-ink underline"
          onClick={() => void api.showFile(m.path as string).catch(fail)}
        >
          Show in folder
        </Button>
      )}
    </div>
  );
}

function Counts() {
  const p = useProject();
  const me = p.users.find((u) => u.id === p.project.userId);
  const codings = Object.values(p.counts).reduce((a, b) => a + b, 0);
  return (
    <>
      <span className="hidden min-[1200px]:inline">
        {plural(p.sources.length, "source")}, {plural(p.codes.length, "code")}, {plural(codings, "coding")}
      </span>
      <DropMenu
        align="end"
        trigger={
          <Button look="plain" className="h-6">
            Coding as {me?.name ?? "nobody"} <CaretDown size={10} />
          </Button>
        }
        items={[
          ...p.users.map((u) => ({
            label: u.name,
            checked: u.id === p.project.userId,
            run: () => void run({ op: "setCoder", userId: u.id }, `Now coding as ${u.name}.`),
          })),
          null,
          { label: "Manage coders…", run: () => show({ type: "settings", page: "project" }) },
        ]}
      />
    </>
  );
}

export function StatusBar({ open }: { open: boolean }) {
  return (
    <footer className="weave flex h-[26px] shrink-0 items-center gap-3 border-t border-line-2 bg-frame pr-1.5 pl-3 text-12 text-ink-2">
      {/* Always in the page, because screen readers miss a region that appears with its text. */}
      <div role="status" className="flex min-w-0 items-center">
        <Doing />
        <Told />
      </div>
      <div className="ml-auto flex shrink-0 items-center gap-1">{open && <Counts />}</div>
    </footer>
  );
}
