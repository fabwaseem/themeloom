// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useQuery } from "@tanstack/react-query";
import { Empty, Thread } from "@/components/ui";
import { useProject } from "@/lib/actions";
import { plural } from "@/lib/format";
import { api } from "@/lib/ipc";
import { emptyQuery, go, jump } from "@/lib/store";
import { Head, Result, SaveAs } from "./parts";

/** Which source brought which new code. When the rows run dry, new interviews add little. */
export function Growth() {
  const p = useProject();
  const r = useQuery({ queryKey: ["p", "growth"], queryFn: api.growth });
  return (
    <div className="flex min-w-0 flex-1 flex-col">
      <Head
        title="New codes in each source"
        note="A code counts as new in the first source that uses it, in the order of your source list. A long run without new codes is one sign that more interviews may add little."
      >
        <SaveAs wanted={{ kind: "growth" }} name="New codes in each source" disabled={!r.data?.length} />
      </Head>
      <Result q={r}>
        {(rows) => {
          if (!rows.length) return <Empty title="Nothing coded yet" text="Code a passage and come back." />;
          const last = rows.findLastIndex((x) => x.fresh.length);
          const dry = rows.length - 1 - last;
          return (
            <div className="min-h-0 flex-1 overflow-auto px-3 py-3">
              <p className="mb-3 px-2">
                {dry
                  ? `No new code in the last ${plural(dry, "coded source")}.`
                  : "The latest coded source still brought a new code."}
              </p>
              <table className="grid-table w-full">
                <thead>
                  <tr>
                    <th className="w-[210px] px-2 py-1.5">Source</th>
                    <th className="py-1.5 pr-4">New codes</th>
                    <th className="w-[70px] py-1.5 pr-4 !text-right">New</th>
                    <th className="w-[90px] px-2 py-1.5 !text-right">So far</th>
                  </tr>
                </thead>
                <tbody>
                  {rows.map((g) => (
                    <tr key={g.sourceId}>
                      <td className="max-w-[210px] border-b px-2 py-2 align-top">
                        <button
                          type="button"
                          className="max-w-full truncate hover:underline"
                          onClick={() => jump(g.sourceId)}
                        >
                          {p.sources.find((s) => s.id === g.sourceId)?.name}
                        </button>
                        <div className="text-12 text-ink-2">{plural(g.codings, "coding")}</div>
                      </td>
                      <td className="border-b py-2 pr-4 align-top">
                        <div className="flex flex-wrap gap-x-3.5 gap-y-1">
                          {g.fresh.map((id) => {
                            const c = p.codes.find((x) => x.id === id);
                            return c ? (
                              <button
                                key={id}
                                type="button"
                                className="flex min-h-6 items-center gap-1.5 hover:underline"
                                onClick={() => go("quotes", { query: { ...emptyQuery, any: [id] } })}
                              >
                                <Thread colour={c.colour} /> {c.name}
                              </button>
                            ) : null;
                          })}
                          {!g.fresh.length && <span className="text-ink-2">None</span>}
                        </div>
                      </td>
                      <td className="border-b py-2 pr-4 text-right align-top">{g.fresh.length}</td>
                      <td className="border-b px-2 py-2 text-right align-top">{g.known}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          );
        }}
      </Result>
    </div>
  );
}
