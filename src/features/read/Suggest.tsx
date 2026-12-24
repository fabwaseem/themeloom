// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Check as Tick, X } from "@phosphor-icons/react";
import { useState } from "react";
import { Button, Check, Fault, IconButton, Spinner, Thread } from "@/components/ui";
import { applyCodes, settle, useInfo, useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { type AppError, api, asError, type Suggested, type Suggestion } from "@/lib/ipc";
import { jump, set, show, ui } from "@/lib/store";

const WHERE = {
  ollama: "a model on this computer",
  openai: "the service you entered",
  anthropic: "Anthropic",
};

/** Suggestions wait here until each one is accepted or refused. */
export function Suggest({
  sourceId,
  list,
  setList,
}: {
  sourceId: string;
  list: Suggestion[];
  setList: (l: Suggestion[]) => void;
}) {
  const p = useProject();
  const { settings } = useInfo();
  const a = settings.assist;
  const [fresh, setFresh] = useState(false);
  const [busy, setBusy] = useState<{ id: string; what: string } | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [got, setGot] = useState<Suggested | null>(null);
  const [start] = useState(() => ui().current);
  const part = start?.start != null && start.sourceId === sourceId ? start : null;
  const ask = async () => {
    const id = crypto.randomUUID();
    setError(null);
    setBusy({ id, what: "Asking" });
    try {
      await settle();
      const r = await api.suggest(
        { sourceId, start: part?.start ?? 0, end: part?.end ?? 0, codes: [], newCodes: fresh },
        id,
        (t) => setBusy({ id, what: t.what }),
      );
      setGot(r);
      setList(r.list);
    } catch (e) {
      const err = asError(e);
      if (err.kind !== "cancelled") setError(err);
    }
    setBusy(null);
  };
  const drop = (s: Suggestion) => setList(list.filter((x) => x !== s));
  const take = async (s: Suggestion) => {
    const place = { sourceId, start: s.start, end: s.end };
    const known = s.newCode
      ? p.codes.find((c) => c.name.toLowerCase() === s.newCode?.toLowerCase())?.id
      : s.codeId;
    if (await applyCodes(place, known ? [known] : [], known ? undefined : (s.newCode ?? undefined))) drop(s);
  };
  const off = !a.on || a.agreed !== a.provider;
  return (
    <div className="flex h-full flex-col">
      <header className="flex shrink-0 items-center border-b py-1 pr-1 pl-3">
        <h2 className="flex-1">Suggestions</h2>
        <IconButton label="Close suggestions" onClick={() => set({ suggesting: false })}>
          <X size={14} />
        </IconButton>
      </header>
      <div className="flex shrink-0 flex-col gap-2 border-b p-3">
        {off ? (
          <>
            <p className="text-pretty">
              A language model can propose passages for your codes. You accept or refuse each one. This is off
              until you set it up.
            </p>
            <Button className="self-start" onClick={() => show({ type: "settings", page: "suggestions" })}>
              Set up suggestions…
            </Button>
          </>
        ) : (
          <>
            <p className="text-pretty text-ink-2">
              {part ? "The marked passage" : "This text"} and your code definitions go to {WHERE[a.provider]}.
            </p>
            <Check
              label="Also propose new codes"
              checked={fresh}
              onChange={(e) => setFresh(e.target.checked)}
            />
            {busy ? (
              <div role="status" className="flex items-center gap-2">
                <Spinner />
                <span className="min-w-0 flex-1 truncate">{busy.what}</span>
                <Button onClick={() => void api.cancel(busy.id)}>Cancel</Button>
              </div>
            ) : (
              <Button look="main" className="self-start" onClick={() => void ask()}>
                Suggest codes
              </Button>
            )}
          </>
        )}
        {error && <Fault error={error} />}
        {got && !busy && (
          <p className="text-12 text-ink-2">
            {plural(list.length, "suggestion")} to review.
            {got.refused > 0 &&
              ` ${plural(got.refused, "was", "were")} dropped because the words or the code did not match.`}
          </p>
        )}
      </div>
      <div className="min-h-0 flex-1 overflow-auto">
        {list.map((s) => {
          const code = p.codes.find((c) => c.id === s.codeId);
          return (
            <article key={`${s.start}-${s.end}-${s.codeId}${s.newCode}`} className="border-b p-3">
              <button
                type="button"
                className="mb-1 line-clamp-5 w-full text-left font-serif text-14 leading-[1.45] hover:underline"
                onClick={() => jump(sourceId, { start: s.start, end: s.end })}
              >
                {s.text}
              </button>
              <div className="flex items-center gap-1.5">
                {code && <Thread colour={code.colour} />}
                <span className="truncate font-semibold">{code?.name ?? s.newCode}</span>
                {!code && <span className="shrink-0 text-12 text-ink-2">new code</span>}
              </div>
              {s.reason && <p className="mt-0.5 text-12 text-pretty text-ink-2">{s.reason}</p>}
              <div className="mt-2 flex gap-1.5">
                <Button onClick={() => void take(s)}>
                  <Tick size={13} weight="bold" /> Accept
                </Button>
                <Button look="plain" onClick={() => drop(s)}>
                  Refuse
                </Button>
              </div>
            </article>
          );
        })}
      </div>
    </div>
  );
}
