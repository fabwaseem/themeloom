// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Findings: weighing quotes, the trail, checking a manuscript, decisions and the evidence pack.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { CHAPTER } from "./chapter.mjs";
import { out, pick, suite, wait } from "./kit.mjs";

const failed = await suite("findings", [
  [
    "start: the sample has findings with quotes for and against",
    async (k) => {
      await k.sample();
      await k.view("Findings");
      const list = k.page.getByRole("complementary", { name: "List of findings" });
      await list.getByText("People come with a broken thing").waitFor();
      assert.match(await list.innerText(), /5 for, 1 against, \d+ to weigh/);
      assert.match(await k.page.getByRole("main").innerText(), /Supported by Marta, Samira, Dirk, Leila/);
    },
  ],
  [
    "the trail names coder, day and the name a code had before",
    async (k) => {
      await k.page.locator("[data-quote]").first().focus();
      const t = await k.page.getByRole("complementary", { name: "Trail of the chosen quote" }).innerText();
      assert.match(t, /Coded as “Lonely at home”, now/);
      assert.match(t, /Merged “Lonely at home” and “Company”/);
      assert.match(t, /Nobody talks about one without the other/);
      assert.match(t, /Ida Brandt/);
    },
  ],
  [
    "a pile is weighed with the keyboard and undone",
    async (k) => {
      const count = async () => (await k.project()).evidence.length;
      const was = await count();
      const pile = k.page.getByRole("region", { name: "Not weighed yet" });
      const n = await pile.locator("[data-quote]").count();
      await pile.locator("[data-quote]").first().focus();
      await k.page.keyboard.press("f");
      await wait(500);
      assert.equal(await pile.locator("[data-quote]").count(), n - 1);
      // The next one has the focus already.
      await k.page.keyboard.press("a");
      await wait(500);
      assert.equal(await count(), was + 2);
      assert.equal(await pile.locator("[data-quote]").count(), n - 2);
      await k.undo();
      await k.undo();
      assert.equal(await count(), was);
    },
  ],
  [
    "a new finding from its sentence to its evidence",
    async (k) => {
      await k.button("New finding").click();
      const claim = k.page.getByLabel("Finding 4");
      await claim.fill("Visitors value that nobody sighs");
      await claim.blur();
      await wait(300);
      const codes = k.page.getByLabel("Rests on these codes").last();
      await codes.fill("Patience");
      await k.page.keyboard.press("Enter");
      await wait(500);
      const pile = k.page.getByRole("region", { name: "Not weighed yet" });
      await pile.getByText("Nobody sighed").first().waitFor();
      await pile
        .locator("[data-quote]")
        .filter({ hasText: "At the counter in a shop they sigh" })
        .getByRole("button", { name: "Supports" })
        .click();
      await wait(400);
      const p = await k.project();
      const f = p.findings.find((x) => x.claim === "Visitors value that nobody sighs");
      const e = p.evidence.filter((x) => x.findingId === f.id);
      assert.deepEqual(
        [e.length, e[0].stance, e[0].words],
        [1, "for", "You notice that. At the counter in a shop they sigh."],
      );
    },
  ],
  [
    "a quote whose text was edited asks to be looked at again",
    async (k) => {
      const p = await k.project();
      const s = p.sources.find((x) => x.name.includes("Dirk"));
      const v = await k.call("source_view", { id: s.id });
      const at = [...v.text].join("").indexOf("You notice that. At the counter");
      await k.call("mutate", {
        op: { op: "editText", sourceId: s.id, changes: [{ from: at + 4, to: at + 10, insert: "feel" }] },
      });
      await k.view("Quotes");
      await k.page.evaluate(() => location.reload());
      await k.page.getByRole("navigation", { name: "Views" }).waitFor();
      await k.view("Findings");
      await k.page.getByRole("button", { name: /Visitors value that nobody sighs/ }).click();
      await k.page.getByText("The text was edited after you weighed this").waitFor();
      await k.button("Still counts").click();
      await k.page.getByText("The text was edited after you weighed this").waitFor({ state: "detached" });
      await k.undo();
      await k.undo();
    },
  ],
  [
    "a manuscript is checked word by word",
    async (k) => {
      await k.tab("Check a manuscript");
      const file = out("chapter.txt");
      writeFileSync(file, CHAPTER);
      pick(file);
      await k.button("Choose a manuscript…").click();
      await k.done();
      const main = k.page.getByRole("main");
      await main.getByText("6 quotations in").waitFor();
      const t = await main.innerText();
      assert.match(t, /3 word for word, 1 with other words, 1 to look at again, 1 not found/);
      assert.match(t, /A word that can turn the meaning around differs/);
      assert.match(t, /You name Joris, but Dirk said this/);
      assert.match(t, /Nobody in this project said this/);
      await k.button("Copy the exact words").click();
      await wait(200);
      assert.equal(
        await k.page.evaluate(() => window.__copied),
        "It is most of why I stay. The zips are an excuse. I would not say that at the general meeting, but the zips are an excuse",
      );
      pick(out("checked.docx"));
      await k.button("Save as…").click();
      await k.item("Word document").click();
      await wait(600);
      assert.ok(readFileSync(out("checked.docx")).length > 3000);
      await main.getByRole("button", { name: /Interview.*Marta/ }).click();
      await wait(500);
      assert.equal(await k.page.evaluate(() => !!document.querySelector(".cm-content")), true);
    },
  ],
  [
    "decisions are recorded, take a reason, and show what was undone",
    async (k) => {
      await k.view("Codebook");
      await k.code("Saving money").click();
      await k.button("Merge into…").click();
      await k
        .dialog()
        .getByRole("radio")
        .filter({ hasNot: k.page.locator("[disabled]") })
        .first()
        .waitFor();
      await k.dialog().locator("label").filter({ hasText: "Tools and parts" }).click();
      await k.dialog().getByRole("button", { name: "Merge", exact: true }).click();
      await k.button("Add a reason").click();
      await k.dialog().getByLabel("Reason").fill("People talk of both in one breath.");
      await k.dialog().getByRole("button", { name: "Save" }).click();
      await wait(400);
      await k.view("Findings");
      await k.tab("Decisions");
      const main = k.page.getByRole("main");
      await main.getByText(/Merged “Saving money” into “Tools and parts”/).waitFor();
      assert.equal(
        await main.getByLabel("Reason", { exact: true }).first().inputValue(),
        "People talk of both in one breath.",
      );
      await k.page.getByRole("tab", { name: "Decisions" }).focus();
      await k.undo();
      await main.getByText(/Merged “Saving money” into/).waitFor({ state: "detached" });
      await main.getByLabel(/Show \d+ undone/).check();
      await main.getByText(/Merged “Saving money” into/).waitFor();
    },
  ],
  [
    "the evidence pack opens on its own and hides names",
    async (k) => {
      await k.button("Evidence pack…").click();
      pick(out("pack.html"));
      await k.dialog().getByLabel("Replace names").check();
      await k.dialog().getByRole("button", { name: "Save web page…" }).click();
      await wait(800);
      const html = readFileSync(out("pack.html"), "utf8");
      assert.ok(
        html.includes('id="F1.1"') &&
          html.includes("default-src 'none'") &&
          !/<script|<img|<link/i.test(html),
      );
      const text = html.replace(/<style>[\s\S]*?<\/style>/, "").replace(/<[^>]+>/g, " ");
      assert.ok(
        !/\b(Marta|Joris|Samira|Anneke|Dirk|Leila|Ida Brandt)\b/.test(text),
        text.match(/.{40}\b(Marta|Joris|Samira|Anneke|Dirk|Leila|Ida Brandt)\b.{30}/)?.[0],
      );
      assert.ok(/\bP1\b/.test(text) && /Coder A/.test(text));
    },
  ],
  [
    "new codes for each source",
    async (k) => {
      await k.view("Analysis");
      await k.tab("New codes");
      await k.page.getByText(/No new code in the last \d+ coded sources/).waitFor();
    },
  ],
]);
process.exit(failed ? 1 : 0);
