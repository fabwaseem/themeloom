// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// The sample study: codebook, quotes, cases, memos, analysis, themes and reports.
import assert from "node:assert/strict";
import { readFileSync, statSync } from "node:fs";
import { out, pick, suite, wait } from "./kit.mjs";

const failed = await suite("sample", [
  [
    "start: the sample opens within seconds",
    async (k) => {
      const t = Date.now();
      await k.sample();
      assert.ok(Date.now() - t < 10_000);
      const p = await k.project();
      assert.equal(p.sources.length, 9);
      assert.equal(p.codes.length, 28);
    },
  ],
  [
    "codebook: rename, define, move, key, dye",
    async (k) => {
      await k.view("Codebook");
      await k.code("Patience").click();
      await k.page.getByLabel("Name of the code").fill("Patience and pace");
      await k.page.getByLabel("Name of the code").press("Enter");
      await k.page.getByLabel("Definition").fill("Giving a repair the time it needs.");
      await k.page.getByLabel("Definition").blur();
      await k.page.getByRole("radio", { name: "Weld" }).click();
      await wait(300);
      const c = (await k.project()).codes.find((x) => x.name === "Patience and pace");
      assert.equal(c.definition, "Giving a repair the time it needs.");
      await k
        .code("Patience and pace")
        .focus()
        .catch(() => {});
      await k.page.getByRole("tree").focus();
      const names = async () =>
        (await k.project()).codes.filter((x) => x.parentId === c.parentId).map((x) => x.name);
      const before = await names();
      await k.page.keyboard.press("Alt+ArrowDown");
      await wait(300);
      const after = await names();
      assert.equal(after.indexOf("Patience and pace"), before.indexOf("Patience and pace") + 1);
      await k.drag(k.code("Friction"), k.code("Tiredness"));
      const p = await k.project();
      const id = (n) => p.codes.find((x) => x.name === n);
      assert.equal(id("Friction").parentId, id("Tiredness").id);
      for (let i = 0; i < 5; i++) await k.undo();
      assert.ok((await k.project()).codes.some((x) => x.name === "Patience"));
    },
  ],
  [
    "codebook: merge and split, both undone in one step",
    async (k) => {
      const was = (await k.project()).counts;
      const id = async (n) => (await k.project()).codes.find((x) => x.name === n)?.id;
      await k.code("Saving money").click();
      await k.button("Merge into…").click();
      await k
        .dialog()
        .locator("select, [role=combobox]")
        .first()
        .selectOption({ label: "Anger at waste" })
        .catch(async () => {
          await k.dialog().getByText("Anger at waste").first().click();
        });
      await k
        .dialog()
        .getByRole("button", { name: /^Merge/ })
        .click();
      await wait(400);
      assert.equal(await id("Saving money"), undefined);
      await k.undo();
      assert.deepEqual((await k.project()).counts, was);
      await k.code("Belonging").click();
      await k.button("Split…").click();
      await k.dialog().getByLabel("Name of the new code").fill("Hooks and chairs");
      const boxes = k.dialog().getByRole("checkbox");
      await wait(300);
      await boxes.nth(2).check();
      await boxes.nth(3).check();
      await k
        .dialog()
        .getByRole("button", { name: /^(Split|Move)/ })
        .click();
      await wait(400);
      const p = await k.project();
      const fresh = p.codes.find((x) => x.name === "Hooks and chairs");
      assert.ok(p.counts[fresh.id] >= 1);
      await k.undo();
      assert.deepEqual((await k.project()).counts, was);
    },
  ],
  [
    "quotes: and, or, not, near and attributes narrow the list",
    async (k) => {
      await k.view("Quotes");
      const n = async () => {
        await wait(350);
        return Number(
          (await k.page.getByRole("status").filter({ hasText: /quote/ }).first().innerText()).match(
            /[\d,]+/,
          )[0],
        );
      };
      const put = async (field, name) => {
        await k.page.getByRole("combobox", { name: field, exact: true }).fill(name);
        await k.page.keyboard.press("Enter");
        await k.page.keyboard.press("Escape");
      };
      const all = await n();
      await put("With any of these codes", "Pride in a repair");
      const pride = await n();
      assert.ok(pride > 0 && pride < all);
      await put("And also", "First repair");
      const both = await n();
      assert.ok(both > 0 && both < pride);
      await k.page.getByText(/coded Pride in a repair, that also carry First repair/).waitFor();
      await k.button("Remove First repair").click();
      await put("But not", "First repair");
      assert.equal(await n(), pride - both);
      await k.button("Remove First repair").click();
      await put("Near", "Learning by doing");
      const near = await n();
      assert.ok(near > 0 && near < pride);
      await k.button("Remove Learning by doing").click();
      await k.button("Limit by attribute").click();
      await k.page.getByLabel("Attribute", { exact: true }).selectOption({ label: "Role" });
      await k.page.getByLabel("Value").fill("Volunteer");
      const volunteers = await n();
      assert.ok(volunteers > 0 && volunteers < pride);
    },
  ],
  [
    "quotes: one click goes to the exact place in the text",
    async (k) => {
      const first = k.page.getByRole("article").first().getByRole("button").first();
      const words = (await first.innerText()).trim();
      await first.click();
      await k.page.locator(".cm-content").waitFor();
      await wait(400);
      assert.equal(
        (
          await k.page.getByRole("complementary", { name: "Passage" }).locator("blockquote").innerText()
        ).trim(),
        words,
      );
      const r = await k.where(words.slice(0, 20));
      assert.ok(r.y1 > 100 && r.y1 < 800, "the passage is on the screen");
    },
  ],
  [
    "cases: edit a value, add an attribute, undo",
    async (k) => {
      await k.view("Cases");
      const age = k.page.getByRole("row", { name: /Marta/ }).getByLabel("Age");
      await age.fill("72");
      await age.press("Enter");
      await wait(250);
      const v = async () => {
        const p = await k.project();
        const a = p.attributes.find((x) => x.name === "Age").id;
        return p.values.find(
          (x) => x.attributeId === a && x.targetId === p.cases.find((c) => c.name === "Marta").id,
        ).value;
      };
      assert.equal(await v(), "72");
      await age.fill("many");
      await age.press("Enter");
      await wait(300);
      assert.equal(await v(), "72", "a word is refused in a number field");
      await k.button("Close message").click();
      await k.button("New attribute").click();
      await k.dialog().getByLabel("Name").fill("District");
      await k
        .dialog()
        .getByRole("button", { name: /^(Add|Save|Create)/ })
        .click();
      await k.page.getByRole("columnheader", { name: "District" }).waitFor();
      await k.page.locator("h1").first().click();
      await k.undo();
      await k.undo();
      assert.equal(await v(), "71");
    },
  ],
  [
    "analysis: table numbers match the quotes behind them",
    async (k) => {
      await k.view("Analysis");
      await k.tab("Codes by case");
      const cell = k.page
        .getByRole("row", { name: /Space and rent/ })
        .getByRole("button")
        .nth(1);
      const row = k.page.getByRole("row", { name: /Space and rent/ });
      const n = Number(await row.getByRole("button").nth(3).innerText());
      assert.ok(n > 0, await cell.innerText());
      await row.getByRole("button").nth(3).click();
      await wait(400);
      assert.match(
        await k.page.getByRole("status").filter({ hasText: /quote/ }).first().innerText(),
        new RegExp(`^${n} quote`),
      );
      await k.view("Analysis");
      await k.tab("Codes together");
      await k.button("Pride in a repair and First repair: 3", { exact: true }).click();
      await wait(400);
      assert.match(
        await k.page.getByRole("status").filter({ hasText: /quote/ }).first().innerText(),
        /^3 quotes/,
      );
    },
  ],
  [
    "analysis: words, context and agreement",
    async (k) => {
      await k.view("Analysis");
      await k.tab("Words");
      await k.page.getByRole("button", { name: /^people/ }).click();
      await k.page.getByText("“people” in context").waitFor();
      await k.page.getByLabel("Word or phrase").fill("hook");
      await k.page.getByText("“hook” in context").waitFor();
      await wait(300);
      await k.page.getByTitle("Show in the text").first().click();
      await k.page.locator(".cm-content").waitFor();
      await wait(300);
      assert.equal(await k.page.evaluate(() => String(getSelection())), "hook");
      await k.view("Analysis");
      await k.tab("Agreement");
      const sum = k.page.getByRole("complementary", { name: "How this was calculated" });
      await sum.getByText(/Cohen's kappa: 0\.6/).waitFor();
      // The sum on screen must come out with a calculator.
      const text = await sum.innerText();
      const [, a, b, c] = text.match(/\(([\d.]+) − ([\d.]+)\) \/ \(1 − [\d.]+\) = ([\d.]+)/).map(Number);
      assert.ok(Math.abs((a - b) / (1 - b) - c) < 0.0006, text);
      const p = await k.project();
      const q = {
        a: p.users[0].id,
        b: p.users[1].id,
        codes: p.codes.filter((x) => x.codable).map((x) => x.id),
        unit: "character",
        subcodes: false,
        bothOnly: true,
        filter: { sources: [], groups: [], cases: [], users: [], attributes: [] },
      };
      const r = (await k.call("compare", { query: q })).pooled;
      const po = (r.both + r.neither) / r.n;
      const pe =
        ((r.both + r.onlyA) * (r.both + r.onlyB) + (r.onlyB + r.neither) * (r.onlyA + r.neither)) / r.n ** 2;
      assert.ok(Math.abs((po - pe) / (1 - pe) - r.kappa) < 1e-9);
    },
  ],
  [
    "themes: drag a code into a theme, make a theme, undo",
    async (k) => {
      await k.view("Themes");
      const row = k.page.getByRole("button", { name: "Pride in a repair", exact: true });
      const theme = k.page.locator("[data-drop=theme]").nth(1);
      const b = await theme.boundingBox();
      await k.drag(row, { x: b.x + 80, y: b.y + 60 });
      let p = await k.project();
      const pride = p.codes.find((c) => c.name === "Pride in a repair").id;
      const in2 = () => p.sets.filter((s) => s.kind === "theme")[1].members.some((m) => m.id === pride);
      assert.ok(in2());
      await k.undo();
      p = await k.project();
      assert.ok(!in2());
      await k.button("New theme").first().click();
      await wait(300);
      assert.equal((await k.project()).sets.filter((s) => s.kind === "theme").length, 5);
      await k.undo();
    },
  ],
  [
    "reports: Word, Excel and CSV are written",
    async (k) => {
      for (const [view, tab, name] of [
        ["Codebook", null, "codebook"],
        ["Quotes", null, "quotes"],
        ["Memos", null, "memos"],
        ["Cases", null, "cases"],
        ["Analysis", "Codes by case", "matrix"],
        ["Analysis", "Codes together", "together"],
        ["Analysis", "Agreement", "agreement"],
        ["Analysis", "Words", "words"],
      ]) {
        await k.view(view);
        if (tab) await k.tab(tab);
        if (view === "Quotes" && (await k.button("Start over").first().isEnabled()))
          await k.button("Start over").first().click();
        await wait(300);
        for (const [kind, label, head] of [
          ["docx", "Word document", "PK"],
          ["xlsx", "Excel workbook", "PK"],
          ["csv", "CSV", null],
        ]) {
          const path = out(`${name}.${kind}`);
          pick(path);
          await k.button("Save as…").click();
          await k.item(label).click();
          for (let i = 0; i < 40 && !k.exists(path); i++) await wait(50);
          await wait(150);
          assert.ok(statSync(path).size > 100, path);
          if (head) assert.equal(readFileSync(path).subarray(0, 2).toString(), head);
        }
      }
      const csv = readFileSync(out("quotes.csv"), "utf8");
      assert.match(csv, /Honestly\? I came because the house was quiet\./);
    },
  ],
  [
    "go to anything finds codes, sources and commands",
    async (k) => {
      await k.page.keyboard.press("Control+k");
      await k.page.keyboard.type("friction");
      await wait(200);
      await k.page.keyboard.press("Enter");
      await wait(400);
      await k.page.keyboard.press("Control+k");
      await k.page.keyboard.type("interview 3");
      await wait(200);
      await k.page.keyboard.press("Enter");
      await k.page.getByRole("heading", { name: "Interview 3 Samira" }).waitFor();
      await k.page.keyboard.press("F1");
      await k
        .dialog()
        .getByText(/shortcuts/i)
        .first()
        .waitFor();
      await k.page.keyboard.press("Escape");
    },
  ],
  [
    "printing lays out the text with its codes",
    async (k) => {
      await k.page.evaluate(() => {
        window.print = () => {};
        window.dispatchEvent(new Event("beforeprint"));
      });
      const paper = k.page.locator(".paper");
      assert.match(await paper.evaluate((e) => e.textContent), /Interview 3 Samira.*Samira:/s);
      await k.page.emulateMedia({ media: "print" });
      assert.ok(await paper.isVisible());
      assert.ok(!(await k.page.locator(".screen").isVisible()));
      await k.page.emulateMedia({ media: "screen" });
      await k.page.evaluate(() => window.dispatchEvent(new Event("afterprint")));
      assert.equal(await paper.count(), 0);
    },
  ],
]);
process.exit(failed ? 1 : 0);
