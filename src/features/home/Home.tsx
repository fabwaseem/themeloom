// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { DotsThree, DownloadSimple, Plus, Warning } from "@phosphor-icons/react";
import { useMemo } from "react";
import { Button, ContextMenu, DropMenu, Fault, type Item, Spinner } from "@/components/ui";
import { client, fail, importProject, openProject, openSample, useLibrary } from "@/lib/actions";
import { dyed, useDark } from "@/lib/dye";
import { plural, when } from "@/lib/format";
import { api, asError, type Card } from "@/lib/ipc";
import { say, show } from "@/lib/store";

const again = () => client.invalidateQueries({ queryKey: ["library"] });

/** A woven swatch in the colours of the project's largest codes. */
function Cloth({ threads, seed, height = 64 }: { threads: string[]; seed: string; height?: number }) {
  const dark = useDark();
  const id = `cloth-${seed}`;
  const warps = useMemo(() => {
    let h = 7;
    for (const c of seed) h = (h * 31 + c.charCodeAt(0)) >>> 0;
    const out: { x: number; w: number; c: string }[] = [];
    let x = 0;
    for (let i = 0; x < 400; i++) {
      h = (Math.imul(h, 1103515245) + 12345) >>> 0;
      const w = 4 + ((h >>> 16) % 4) * 4;
      if (threads.length && i % 3 !== 0) out.push({ x, w, c: threads[(h >>> 8) % threads.length] as string });
      x += w;
    }
    return out;
  }, [threads, seed]);
  return (
    <svg
      className="block w-full"
      height={height}
      viewBox={`0 0 400 ${height}`}
      preserveAspectRatio="xMinYMin slice"
      aria-hidden
    >
      <defs>
        {/* A 2/2 twill: each weft goes over two warps and starts one further than the last. */}
        <pattern id={id} width="4" height="4" patternUnits="userSpaceOnUse">
          <path
            d="M0 0h2v1H0zM1 1h2v1H1zM2 2h2v1H2zM3 3h1v1H3zM0 3h1v1H0z"
            fill="var(--panel)"
            fillOpacity=".7"
          />
        </pattern>
      </defs>
      <rect width="400" height={height} fill="var(--panel)" />
      {warps.map((w) => (
        <rect key={w.x} x={w.x} width={w.w} height={height} fill={dyed(w.c, dark)} />
      ))}
      <rect width="400" height={height} fill={`url(#${id})`} />
    </svg>
  );
}

function Project({ card }: { card: Card }) {
  const items = (): Item[] => [
    { label: "Open", disabled: !!card.problem, run: () => void openProject(card.id) },
    null,
    {
      label: "Remove…",
      danger: true,
      run: () =>
        show({
          type: "confirm",
          title: `Remove “${card.name}”?`,
          text: "The project moves to Removed projects below. You can put it back from there.",
          yes: "Remove",
          run: () =>
            api.removeProject(card.id).then(() => {
              void again();
              say(`“${card.name}” was moved to Removed projects.`);
            }, fail),
        }),
    },
  ];
  return (
    <ContextMenu
      items={items}
      className="relative flex flex-col overflow-hidden rounded-[5px] border border-line-2 bg-raised hover:border-ink-2"
    >
      <button
        type="button"
        className="flex flex-1 flex-col text-left -outline-offset-2"
        disabled={!!card.problem}
        onClick={() => void openProject(card.id)}
      >
        <Cloth threads={card.threads} seed={card.id} />
        <span className="flex flex-1 flex-col gap-1 border-t px-3 pt-2.5 pb-2">
          <span className="line-clamp-2 font-serif text-17 leading-[1.25]">{card.name}</span>
          {card.problem ? (
            <span className="flex gap-1.5 text-fault">
              <Warning size={14} className="mt-0.5 shrink-0" />
              {card.problem}
            </span>
          ) : (
            <span className="line-clamp-2 text-12 text-ink-2">{card.description}</span>
          )}
          <span className="mt-auto pt-1 pr-8 text-12 text-ink-3">
            {plural(card.sources, "source")}, {plural(card.codings, "coding")}
            <br />
            {when(card.modified)}
          </span>
        </span>
      </button>
      <div className="absolute right-1.5 bottom-1.5">
        <DropMenu
          align="end"
          trigger={
            <button type="button" aria-label={`More for ${card.name}`} className="btn btn-plain btn-icon">
              <DotsThree size={18} weight="bold" />
            </button>
          }
          items={items()}
        />
      </div>
    </ContextMenu>
  );
}

function Welcome() {
  return (
    <div className="grid min-h-0 flex-1 overflow-auto min-[900px]:grid-cols-[minmax(380px,1fr)_minmax(0,1.1fr)]">
      <div className="flex flex-col justify-center gap-4 px-10 py-10 min-[1200px]:px-20">
        <h1 className="font-serif text-[34px] leading-[1.12] font-[480] tracking-[-0.015em]">
          Show where every finding comes from.
        </h1>
        <p className="max-w-[46ch] font-serif text-17 text-pretty text-ink-2">
          Code interviews, weigh the quotes for and against each finding, and check every quotation in your
          manuscript against the transcripts.
        </p>
        <p className="max-w-[46ch] font-serif text-17 text-pretty text-ink-2">
          The sample is a finished study: six invented interviews at a repair café, coded by two people.
        </p>
        <div className="mt-2 flex flex-wrap gap-2">
          <Button look="main" onClick={() => void openSample()}>
            Open the sample study
          </Button>
          <Button className="h-[30px]" onClick={() => show({ type: "newProject" })}>
            <Plus size={14} /> New project
          </Button>
          <Button className="h-[30px]" onClick={() => void importProject()}>
            <DownloadSimple size={14} /> Import .qdpx
          </Button>
        </div>
        <p className="max-w-[52ch] text-12 text-pretty text-ink-3">
          Import reads projects from NVivo, ATLAS.ti, MAXQDA and other programs that write REFI-QDA files.
          Everything stays on this computer.
        </p>
      </div>
      <div className="relative hidden overflow-hidden border-l border-line-2 min-[900px]:block" aria-hidden>
        <div className="absolute inset-0 [&>svg]:h-full">
          <Cloth
            threads={["#a8402f", "#33497f", "#a98612", "#3f7250", "#7a5534", "#97508f", "#4a7393"]}
            seed="welcome"
            height={400}
          />
        </div>
      </div>
    </div>
  );
}

export default function Home() {
  const { data, error, isPending } = useLibrary();
  if (error)
    return (
      <div className="m-auto max-w-[560px] p-6">
        <Fault error={asError(error)} action={<Button onClick={() => void again()}>Try again</Button>} />
      </div>
    );
  if (isPending)
    return (
      <div className="grid flex-1 place-items-center">
        <Spinner size={18} />
      </div>
    );
  if (!data.projects.length && !data.removed.length) return <Welcome />;
  return (
    <div className="flex min-w-0 flex-1 flex-col bg-sheet">
      <header className="flex shrink-0 flex-wrap items-center gap-2 border-b px-8 py-4">
        <h1 className="mr-auto font-serif text-22">Projects</h1>
        {!data.projects.some((p) => p.sample) && (
          <Button onClick={() => void openSample()}>Open the sample study</Button>
        )}
        <Button onClick={() => void importProject()}>
          <DownloadSimple size={14} /> Import .qdpx
        </Button>
        <Button look="main" onClick={() => show({ type: "newProject" })}>
          <Plus size={14} /> New project
        </Button>
      </header>
      <div className="min-h-0 flex-1 overflow-auto px-8 py-6">
        {data.projects.length === 0 && (
          <p className="text-ink-2">No projects. Make a new one or put one back from below.</p>
        )}
        <div className="grid grid-cols-[repeat(auto-fill,minmax(248px,1fr))] gap-4">
          {data.projects.map((c) => (
            <Project key={c.id} card={c} />
          ))}
        </div>
        {data.removed.length > 0 && (
          <section className="mt-10 max-w-[720px]">
            <h2 className="mb-1">Removed projects</h2>
            {data.removed.map((c) => (
              <div key={c.id} className="flex items-center gap-2 border-b py-1.5">
                <span className="min-w-0 flex-1 truncate font-serif text-14">{c.name}</span>
                <span className="text-12 text-ink-3">{plural(c.codings, "coding")}</span>
                <Button onClick={() => void api.restoreProject(c.id).then(again, fail)}>Put back</Button>
                <Button
                  look="plain"
                  className="text-fault"
                  onClick={() =>
                    show({
                      type: "confirm",
                      title: `Delete “${c.name}” for good?`,
                      text: "Its texts, recordings, codes and backups are deleted from this computer. This cannot be undone.",
                      yes: "Delete for good",
                      danger: true,
                      run: () => api.deleteRemoved(c.id).then(again, fail),
                    })
                  }
                >
                  Delete…
                </Button>
              </div>
            ))}
          </section>
        )}
      </div>
    </div>
  );
}
