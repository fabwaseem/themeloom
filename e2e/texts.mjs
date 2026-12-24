// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Importing texts and coding them. Every check compares stored positions with the words on screen.
import assert from "node:assert/strict";
import { suite, wait } from "./kit.mjs";

const failed = await suite("texts", [
  [
    "start: a new project",
    async (k) => {
      await k.newProject("Garden study");
      await k.page.getByText("Add the first text").waitFor();
    },
  ],
  [
    "all text formats are imported with their exact words",
    async (k) => {
      await k.add("noor.docx", "emoji.txt", "latin.txt", "notes.rtf", "talk.srt", "talk.vtt", "letter.pdf");
      if (await k.page.getByRole("dialog").count()) await k.button("Done").click();
      const p = await k.project();
      assert.equal(p.sources.length, 7);
      const text = async (n) => (await k.stored(n)).view.text;
      assert.match(
        await text("noor"),
        /Beans, mostly\. 🌱 And patience, my mother would say\. Café tables, too: they sit where the naïve/,
      );
      assert.match(await text("noor"), /Month\tHarvest\nJune\tBeans/);
      assert.equal(
        await text("emoji"),
        "Interviewer: How was the garden?\nIbrahim: Good 👩‍🌾👩‍🌾 days and bad days. The soil is tired 🌍.\nIbrahim: We share the water. Everybody shares the water.\n",
      );
      assert.match(await text("latin"), /Où étiez-vous\?\nZoë: Près de la forêt, à côté du café\./);
      assert.match(
        await text("notes"),
        /Field notes\nThe gate was open\. Café closed, ☺ smiling anyway\.\nRain at noon\./,
      );
      assert.match(await text("talk"), /Sana: The bench was empty\.\nSana: Then the children came\./);
      assert.match(await text("letter"), /We ask for a second tap near the gate\./);
    },
  ],
  [
    "a damaged file gives a plain error and changes nothing",
    async (k) => {
      await k.add("broken.pdf");
      await k.page
        .getByText(/broken/)
        .last()
        .waitFor();
      assert.equal((await k.project()).sources.length, 7);
      if (await k.page.getByRole("dialog").count()) await k.button("Done").click();
      else await k.button("Close message").click();
    },
  ],
  [
    "mark words, type a new code, positions are exact around emoji",
    async (k) => {
      await k.source("emoji");
      await k.mark("Good 👩‍🌾👩‍🌾 days");
      await k.page.keyboard.type("Good days");
      await k.page.keyboard.press("Enter");
      await wait(300);
      assert.deepEqual((await k.stored("emoji")).quotes, [["Good days", "Good 👩‍🌾👩‍🌾 days"]]);
      await k.code("Good days").waitFor();
    },
  ],
  [
    "overlapping codes, a number key and words as a code name",
    async (k) => {
      await k.mark("days and bad days");
      await k.page.keyboard.press("Control+i");
      await wait(300);
      await k.code("Good days").click({ button: "right" });
      await k.page.getByRole("menuitem", { name: "Number key" }).hover();
      await k.page.getByRole("menuitemcheckbox", { name: "1", exact: true }).or(k.item("1")).first().click();
      await wait(250);
      await k.mark("The soil is tired 🌍");
      await k.page.keyboard.press("1");
      await wait(300);
      const q = (await k.stored("emoji")).quotes;
      assert.equal(q.length, 3);
      assert.deepEqual(q[1], ["“days and bad days”", "days and bad days"]);
      assert.deepEqual(q[2], ["Good days", "The soil is tired 🌍"]);
    },
  ],
  [
    "drag a code onto marked words, and marked words onto a code",
    async (k) => {
      await k.mark("We share the water");
      const at = await k.where("share the");
      await k.drag(k.code("Good days"), { x: at.x1, y: at.y1 });
      assert.deepEqual((await k.stored("emoji")).quotes.at(-1), ["Good days", "We share the water"]);
      await k.mark("Everybody shares");
      const w = await k.where("Everybody");
      await k.drag({ x: w.x1 + 20, y: w.y1 }, k.code("“days and bad days”"));
      assert.deepEqual((await k.stored("emoji")).quotes.at(-1), ["“days and bad days”", "Everybody shares"]);
    },
  ],
  [
    "editing the text keeps every code on its words",
    async (k) => {
      await k.page.keyboard.press("Escape");
      await k.page.keyboard.press("Control+e");
      const type = async (words, text) => {
        const at = await k.where(words);
        await k.page.mouse.click(at.x1 - 0.5, at.y1);
        await k.page.keyboard.type(text);
      };
      await type("Interviewer:", "🎤 New opening line.\n");
      await type("soil", "good ");
      await type("Everybody", "Yes. ");
      await wait(1200);
      const s = await k.stored("emoji");
      const q = Object.values(s.quotes);
      assert.ok(s.view.text.startsWith("🎤 New opening line.\nInterviewer:"));
      assert.deepEqual(
        q.map((x) => x[1]),
        [
          "Good 👩‍🌾👩‍🌾 days",
          "days and bad days",
          "The good soil is tired 🌍",
          "We share the water",
          "Everybody shares",
        ],
      );
      await k.page.keyboard.press("Control+e");
    },
  ],
  [
    "undo walks back through typing and coding, redo returns",
    async (k) => {
      let steps = 0;
      while ((await k.stored("emoji")).quotes.length && steps++ < 30) await k.undo();
      let s = await k.stored("emoji");
      assert.ok(s.view.text.startsWith("Interviewer: How was the garden?"));
      for (let i = 0; i < steps + 2; i++) await k.page.keyboard.press("Control+y").then(() => wait(120));
      s = await k.stored("emoji");
      assert.ok(s.view.text.startsWith("🎤 New opening line."));
      assert.equal(s.quotes.length, 5);
      assert.ok(s.quotes.some((q) => q[1] === "The good soil is tired 🌍"));
    },
  ],
  [
    "replace names everywhere, codes stay exact",
    async (k) => {
      await k.button("More", { exact: true }).click();
      await k.item("Replace names…").click();
      const d = k.dialog();
      await d.getByRole("textbox").first().fill("Ibrahim");
      await d.getByRole("textbox").nth(1).fill("P1");
      await wait(500);
      await d.getByRole("button", { name: /^Replace/ }).click();
      await wait(500);
      const s = await k.stored("emoji");
      assert.ok(!s.view.text.includes("Ibrahim") && s.view.text.includes("P1: We share"));
      assert.ok(s.quotes.some((q) => q[1] === "We share the water"));
      if (await k.page.getByRole("dialog").count()) await k.page.keyboard.press("Escape");
      await k.undo();
      assert.ok((await k.stored("emoji")).view.text.includes("Ibrahim"));
    },
  ],
  [
    "memo, comment, example and case on a passage",
    async (k) => {
      const at = await k.where("share the");
      await k.page.mouse.click(at.x1 + 3, at.y1);
      await k.page.getByLabel("Comment on this passage").fill("Said twice.");
      await k.page.getByLabel("Comment on this passage").blur();
      await k.button("Mark as a typical example").click();
      await wait(300);
      const s = await k.stored("emoji");
      assert.ok(s.view.selections.some((x) => x.comment === "Said twice."));
      assert.ok(s.view.codings.some((c) => c.example));
      await k.page.keyboard.press("Escape");
      await k.mark("bad days");
      await k.page.keyboard.press("Control+m");
      await k.page.getByLabel("Text of the memo").fill("Ask about the bad days.");
      await k.page.getByLabel("Text of the memo").blur();
      await wait(400);
      const m = (await k.project()).memos;
      assert.equal(m.length, 1);
      assert.equal(m[0].body, "Ask about the bad days.");
      assert.equal(m[0].links[0].kind, "selection");
      await k.view("Read");
    },
  ],
  [
    "code words and an area on a PDF page",
    async (k) => {
      await k.source("letter");
      const page = k.page.locator("[data-page='1']");
      await page.locator("img").waitFor();
      await wait(700);
      const s0 = (await k.stored("letter")).view;
      const boxes = await k.page.evaluate(async (id) => {
        const n = new Float32Array(await window.__TAURI_INTERNALS__.invoke("pdf_layout", { id }));
        return [...n];
      }, s0.source.id);
      const pages = boxes[0];
      const frame = boxes.slice(1, 6);
      const at = s0.text.indexOf("second tap");
      const cell = (i) => boxes.slice(1 + pages * 5 + i * 4, 5 + pages * 5 + i * 4);
      let b = await page.boundingBox();
      const px = (x, y) => ({
        x: b.x + ((x - frame[0]) / frame[2]) * b.width,
        y: b.y + ((frame[1] + frame[3] - y) / frame[3]) * b.height,
      });
      const [f, l] = [cell(at), cell(at + 9)];
      const [a, z] = [px(f[0] + 0.5, (f[1] + f[3]) / 2), px(l[2] - 0.5, (l[1] + l[3]) / 2)];
      await k.page.mouse.move(a.x, a.y);
      await k.page.mouse.down();
      await k.page.mouse.move(z.x, z.y, { steps: 6 });
      await k.page.mouse.up();
      await k.page.keyboard.type("Water");
      await k.page.keyboard.press("Enter");
      await wait(400);
      assert.deepEqual((await k.stored("letter")).quotes, [["Water", "second tap"]]);
      await k.button("Mark areas instead of words").click();
      // The margin of threads has appeared, so the page stands elsewhere now.
      b = await page.boundingBox();
      const [p1, p2] = [px(50, 460), px(200, 420)];
      await k.page.mouse.move(p1.x, p1.y);
      await k.page.mouse.down();
      await k.page.mouse.move(p2.x, p2.y, { steps: 6 });
      await k.page.mouse.up();
      await k.page.keyboard.type("Wat");
      await k.page.keyboard.press("Enter");
      await wait(400);
      const sel = (await k.stored("letter")).view.selections.find((x) => x.x1 !== null);
      for (const [v, w] of [
        [sel.x1, 50],
        [sel.y1, 420],
        [sel.x2, 200],
        [sel.y2, 460],
      ])
        assert.ok(Math.abs(v - w) < 1.5, `${v} is not ${w}`);
    },
  ],
  [
    "everything is there after a restart, on the same source",
    async (k) => {
      const before = await k.project();
      await k.restart();
      await k.page.getByRole("heading", { name: "letter" }).waitFor();
      const after = await k.project();
      assert.deepEqual(after.counts, before.counts);
      assert.equal(after.memos.length, 1);
    },
  ],
]);
process.exit(failed ? 1 : 0);
