// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// A large study: 60 interviews, 600,000 words, 180 codes and 9,000 codings. Every step of the
// daily work has a budget. Run it on the debug build first, then with THEMELOOM_E2E=release: that
// opens the project which the first run imported, because only debug builds can choose files.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { RELEASE } from "./app.mjs";
import { out, pick, root, suite } from "./kit.mjs";

const times = [];
const timed = async (what, budget, work) => {
  const t = performance.now();
  await work();
  const ms = Math.round(performance.now() - t);
  times.push([what, ms, budget]);
};
const failed = await suite(
  "large",
  [
    [
      "start: it is imported",
      async (k) => {
        k.page.setDefaultTimeout(60_000);
        if (RELEASE) return assert.equal((await k.project()).sources.length, 60);
        execFileSync("python", [resolve(root, "tools/large-project.py"), out("large.qdpx")]);
        pick(out("large.qdpx"));
        await timed("Import .qdpx", 30_000, async () => {
          await k.button("Import .qdpx").click();
          await k.page.getByRole("dialog").getByText("Project imported").waitFor();
        });
        await k.dialog().getByRole("button", { name: "Done" }).click();
        const p = await k.project();
        assert.equal(p.sources.length, 60);
        assert.equal(
          Object.values(p.counts).reduce((a, b) => a + b, 0),
          9000,
        );
      },
    ],
    [
      "the daily work keeps to its budgets",
      async (k) => {
        const { page } = k;
        await k.source("Interview 01");
        await page.locator(".cm-content").waitFor();
        await timed("Open another interview", 1000, async () => {
          await k.source("Interview 30");
          await page.locator('.cm-content[aria-label="Text of Interview 30"]').waitFor();
        });
        const words = await page.evaluate(() =>
          document.querySelector(".cm-line").textContent.split(" ").slice(2, 6).join(" "),
        );
        await k.mark(words);
        await page.keyboard.type("Code 7.7");
        await page
          .getByRole("option", { name: /Code 7\.7/ })
          .first()
          .waitFor();
        const n = (await k.project()).sources[29].codings;
        await timed("Code a passage", 700, async () => {
          await page.keyboard.press("Enter");
          while (
            (await page.getByRole("option", { name: /Interview 30/ }).innerText()).match(/\d+$/)[0] !==
            String(n + 1)
          );
        });
        await timed("Undo it", 700, async () => {
          await page.keyboard.press("Control+z");
          while (
            (await page.getByRole("option", { name: /Interview 30/ }).innerText()).match(/\d+$/)[0] !==
            String(n)
          );
        });
        await timed("Show all 9,000 quotes", 2500, async () => {
          await k.view("Quotes");
          await page.locator("article").first().waitFor();
        });
        await timed("Scroll far down the quotes", 1500, async () => {
          await page.evaluate(() => {
            const s = [...document.querySelectorAll("main *, section *")].find(
              (e) => e.scrollHeight > 20_000 && /auto|scroll/.test(getComputedStyle(e).overflowY),
            );
            s.scrollTop = s.scrollHeight / 2;
          });
          await page.locator("article").first().waitFor();
        });
        await timed("Codes together", 4000, async () => {
          await k.view("Analysis");
          await k.tab("Codes together");
          await page.locator("main table, section table").first().waitFor();
        });
        await timed("Word counts", 5000, async () => {
          await k.tab("Words");
          await page.getByText(/different ones counted/).waitFor();
        });
        await timed("Themes map", 2500, () => k.view("Themes"));
        if (!RELEASE)
          await timed("Export .qdpx", 30_000, async () => {
            pick(out("again.qdpx"));
            await page.keyboard.press("Control+Shift+e");
            await page.getByText("Project exported").first().waitFor();
          });
        for (const [what, ms, budget] of times)
          console.log(`      ${what}: ${ms} ms (budget ${budget})${ms > budget ? "  TOO SLOW" : ""}`);
        assert.deepEqual(
          times.filter(([, ms, b]) => ms > b),
          [],
        );
      },
    ],
  ],
  { fresh: !RELEASE },
);
process.exit(failed ? 1 : 0);
