// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef, useState } from "react";
import { Filters, noFilter, ready } from "@/components/Filters";
import { CodeField } from "@/components/Pick";
import { Button, Check, ContextMenu, Empty, Field } from "@/components/ui";
import { saveSettings, useInfo, useProject } from "@/lib/actions";
import { percent, plural } from "@/lib/format";
import { api, type Filter, type Words as W, type WordQuery } from "@/lib/ipc";
import { say, set } from "@/lib/store";
import { Head, Panel, Result, SaveAs } from "./parts";

const LANGUAGES: [string, string][] = [
  ["en", "English"],
  ["de", "German"],
  ["fr", "French"],
  ["es", "Spanish"],
  ["it", "Italian"],
  ["nl", "Dutch"],
  ["pt", "Portuguese"],
];

function List({ d, ignore }: { d: W; ignore: (w: string) => void }) {
  const p = useProject();
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({
    count: d.rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => 28,
    overscan: 20,
  });
  const max = d.rows[0]?.count ?? 1;
  if (!d.rows.length)
    return p.sources.length ? (
      <Empty title="No words to count" text="Take away a limit, or lower the shortest word length." />
    ) : (
      <Empty title="No texts yet" text="Add a text under Read, and its words are counted here." />
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 border-b border-line-2 bg-panel overflow-y-auto px-5 py-1.5 font-semibold [scrollbar-color:transparent_transparent] [scrollbar-gutter:stable]">
        <span className="w-[180px]">Word</span>
        <span className="w-[70px] text-right">Count</span>
        <span className="flex-1" />
        <span className="w-[80px] text-right">Share</span>
        <span className="w-[80px] text-right">Sources</span>
      </div>
      <div ref={box} className="min-h-0 flex-1 overflow-auto [scrollbar-gutter:stable]">
        <div className="relative" style={{ height: v.getTotalSize() }}>
          {v.getVirtualItems().map((i) => {
            const r = d.rows[i.index] as W["rows"][0];
            return (
              <ContextMenu
                key={r.word}
                className="absolute inset-x-0"
                style={{ transform: `translateY(${i.start}px)`, height: 28 }}
                items={() => [
                  { label: "Read in context", run: () => set({ tab: "find", findTerm: r.word }) },
                  { label: `Always leave out “${r.word}”`, run: () => ignore(r.word) },
                ]}
              >
                <button
                  type="button"
                  className="flex h-full w-full items-center border-b px-5 text-left -outline-offset-2 hover:bg-hover"
                  title="Read in context"
                  onClick={() => set({ tab: "find", findTerm: r.word })}
                >
                  <span className="w-[180px] truncate font-serif text-[15px]">{r.word}</span>
                  <span className="w-[70px] text-right">{r.count.toLocaleString()}</span>
                  <span className="mx-4 h-2.5 min-w-0 flex-1">
                    <span
                      className="block h-full rounded-r-[2px] bg-ink-2"
                      style={{ width: `${(r.count / max) * 100}%` }}
                    />
                  </span>
                  <span className="w-[50px] text-right text-ink-2">
                    {percent(r.count / Math.max(1, d.total), 1)}
                  </span>
                  <span className="w-[80px] text-right text-ink-2">{r.sources}</span>
                </button>
              </ContextMenu>
            );
          })}
        </div>
      </div>
    </div>
  );
}

export function Words() {
  const { settings } = useInfo();
  const [codes, setCodes] = useState<string[]>([]);
  const [filter, setFilter] = useState<Filter>(noFilter);
  const [min, setMin] = useState(3);
  const [speakers, setSpeakers] = useState(true);
  const query: WordQuery = {
    codes,
    subcodes: true,
    filter: ready(filter),
    minLength: min,
    languages: settings.stopLanguages,
    ignore: settings.ignoredWords,
    skipSpeakers: speakers,
    numbers: false,
    limit: 2000,
  };
  const q = useQuery({
    queryKey: ["p", "words", query],
    queryFn: () => api.words(query),
    placeholderData: (d) => d,
  });
  return (
    <>
      <Panel>
        <Field label="Inside quotes with">
          {() => (
            <CodeField
              label="Inside quotes with"
              value={codes}
              onChange={setCodes}
              placeholder="Whole texts"
            />
          )}
        </Field>
        <Field label="Shortest word">
          {(id) => (
            <input
              id={id}
              type="number"
              min={1}
              max={20}
              className="input w-[80px]"
              value={min}
              onChange={(e) => setMin(Math.max(1, Math.min(20, Number(e.target.value) || 1)))}
            />
          )}
        </Field>
        <Check
          label="Leave out names of speakers"
          checked={speakers}
          onChange={(e) => setSpeakers(e.target.checked)}
        />
        <fieldset className="flex flex-col gap-1">
          <legend className="mb-1 text-12 text-ink-2">Leave out common words in</legend>
          {LANGUAGES.map(([id, name]) => (
            <Check
              key={id}
              label={name}
              checked={settings.stopLanguages.includes(id)}
              onChange={(e) =>
                void saveSettings({
                  stopLanguages: e.target.checked
                    ? [...settings.stopLanguages, id]
                    : settings.stopLanguages.filter((x) => x !== id),
                })
              }
            />
          ))}
        </fieldset>
        {settings.ignoredWords.length > 0 && (
          <div className="flex flex-col gap-1">
            <span className="text-12 text-ink-2">Also left out</span>
            <p className="font-serif text-14">{settings.ignoredWords.join(", ")}</p>
            <Button className="self-start" onClick={() => void saveSettings({ ignoredWords: [] })}>
              Count them again
            </Button>
          </div>
        )}
        <div className="border-t pt-3">
          <Filters value={filter} onChange={setFilter} />
        </div>
      </Panel>
      <section className="flex min-w-0 flex-1 flex-col">
        <Head
          title="Word frequency"
          note={
            q.data
              ? `${plural(q.data.total, "word")} in all, ${q.data.different.toLocaleString()} different ones counted. Click a word to read it in context.`
              : "Counting"
          }
        >
          <SaveAs wanted={{ kind: "words", query }} name="Words" disabled={!q.data?.rows.length} />
        </Head>
        <Result q={q}>
          {(d) => (
            <List
              d={d}
              ignore={(w) => {
                void saveSettings({ ignoredWords: [...settings.ignoredWords, w] });
                say(`“${w}” is left out from now on.`);
              }}
            />
          )}
        </Result>
      </section>
    </>
  );
}
