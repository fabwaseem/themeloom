// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Check, Dialog, Field } from "@/components/ui";
import { fail, saveReport, settle, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { api, type PackOptions } from "@/lib/ipc";
import { dismiss, go, say } from "@/lib/store";
import { giveReason } from "./Decisions";

/** The reason for the decision that was just made. */
export function Reason() {
  const r = useQuery({ queryKey: ["p", "journal"], queryFn: () => api.journal() });
  const [text, setText] = useState("");
  const e = r.data?.findLast((x) => !x.undone);
  return (
    <Dialog
      title="Why did you decide this?"
      width={460}
      footer={
        <>
          <Button onClick={dismiss}>Cancel</Button>
          <Button
            look="main"
            disabled={!text.trim() || !e}
            onClick={async () => {
              dismiss();
              await giveReason(e?.seq as number, text);
              say("Reason added to the record of decisions.");
            }}
          >
            Save
          </Button>
        </>
      }
    >
      <p className="mb-3 text-pretty text-ink-2">{e?.what}</p>
      <Field label="Reason">
        {(id) => (
          <textarea
            id={id}
            data-first
            rows={4}
            className="input"
            value={text}
            onChange={(x) => setText(x.target.value)}
          />
        )}
      </Field>
    </Dialog>
  );
}

export function Pack() {
  const p = useProject();
  const numbers = useQuery({ queryKey: ["p", "numbers"], queryFn: api.studyNumbers });
  const [o, setO] = useState<PackOptions>({
    findings: [],
    context: true,
    aside: false,
    codebook: true,
    decisions: true,
    hideNames: false,
  });
  const name = `${p.project.name} evidence`;
  const save = async () => {
    try {
      const to = await api.pickSave("html", `${name}.html`);
      if (!to) return;
      await settle();
      await api.savePack(o, to);
      dismiss();
      say("Evidence pack saved.", { path: to });
    } catch (e) {
      dismiss();
      fail(e);
    }
  };
  const box = (key: keyof Omit<PackOptions, "findings">, label: string, hint?: string) => (
    <Check
      label={label}
      hint={hint}
      checked={o[key]}
      onChange={(e) => setO({ ...o, [key]: e.target.checked })}
    />
  );
  if (!p.findings.length)
    return (
      <Dialog
        title="Evidence pack"
        width={460}
        footer={
          <>
            <Button onClick={dismiss}>Cancel</Button>
            <Button
              look="main"
              data-first
              onClick={() => {
                dismiss();
                go("findings", { desk: "findings" });
              }}
            >
              Go to findings
            </Button>
          </>
        }
      >
        <p className="text-pretty">
          An evidence pack leads a reader from each finding to its quotes and decisions. Write down at least
          one finding first.
        </p>
      </Dialog>
    );
  return (
    <Dialog
      title="Evidence pack"
      width={620}
      footer={
        <>
          <Button className="mr-auto" onClick={dismiss}>
            Cancel
          </Button>
          <Button
            onClick={() => {
              dismiss();
              void saveReport({ kind: "findings" }, name, "docx");
            }}
          >
            Save quotes as Word…
          </Button>
          <Button look="main" data-first onClick={() => void save()}>
            Save web page…
          </Button>
        </>
      }
    >
      <p className="max-w-[65ch] text-pretty">
        One file for your supervisor, reviewer or client. It opens in any browser without Themeloom or the
        internet, and leads from {plural(p.findings.length, "finding")} to the quotes for and against, the
        text around them, and who coded them when.
      </p>
      <div className="mt-4 grid gap-x-6 gap-y-3 min-[560px]:grid-cols-2">
        {box("context", "The text around each quote")}
        {box("codebook", "The codebook")}
        {box("decisions", "Decisions and reasons")}
        {box("aside", "Quotes that were set aside")}
        {box(
          "hideNames",
          "Replace names",
          "Cases become P1, P2 and coders become Coder A, Coder B. Read the file before you share it: quotes can still tell who somebody is.",
        )}
      </div>
      <h3 className="mt-5 mb-1">The study in numbers</h3>
      <dl className="selectable grid grid-cols-[auto_1fr] gap-x-5 border-t pt-1.5">
        {numbers.data?.map(([k, v]) => (
          <div key={k} className="col-span-2 grid grid-cols-subgrid py-0.5">
            <dt className="text-ink-2">{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </Dialog>
  );
}
