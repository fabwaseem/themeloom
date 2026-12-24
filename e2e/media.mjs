// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Pictures, sound and film: areas, stretches of time, transcripts that follow the recording,
// speakers as cases, missing files and pictures of a page.
import assert from "node:assert/strict";
import { readdirSync, rmSync } from "node:fs";
import { resolve } from "node:path";
import { dir, files, pick, suite, wait } from "./kit.mjs";

const pickCode = async (k, name) => {
  await k.page.keyboard.type(name);
  await k.page.getByRole("listbox").last().waitFor();
  await k.page.keyboard.press("Enter");
  await wait(400);
};
const open = async (k, name) => {
  const p = await k.project();
  return k.call("source_view", { id: p.sources.find((s) => s.name.startsWith(name)).id });
};

const failed = await suite(
  "media",
  [
    [
      "start: pictures, sound and film are added",
      async (k) => {
        await k.newProject("Media");
        await k.add("garden.jpg", "bench.wav", "walk.mp4");
        const p = await k.project();
        assert.deepEqual(p.sources.map((s) => s.kind).sort(), ["audio", "image", "video"]);
        assert.ok(p.sources.every((s) => s.kind !== "image" || (s.width > 0 && s.height > 0)));
      },
    ],
    [
      "an area of a picture is coded, and shown again after a jump",
      async (k) => {
        await k.source("garden");
        const img = k.page.locator("[data-drop=page] img");
        await img.waitFor();
        const b = await img.boundingBox();
        await k.page.mouse.move(b.x + 40, b.y + 30);
        await k.page.mouse.down();
        await k.page.mouse.move(b.x + 160, b.y + 110, { steps: 6 });
        await k.page.mouse.up();
        await pickCode(k, "Gate");
        const v = await open(k, "garden");
        const s = v.selections[0];
        const scale = v.source.width / b.width;
        assert.equal(v.codings.length, 1);
        for (const [a, e] of [
          [s.x1, 40 * scale],
          [s.y1, 30 * scale],
          [s.x2, 160 * scale],
          [s.y2, 110 * scale],
        ])
          assert.ok(Math.abs(a - e) <= scale + 1, `${a} is not ${e}`);
        await k.view("Quotes");
        await k.page.getByText("Area in a picture").click();
        await img.waitFor();
        await k.page.locator('[title="Gate"]').first().waitFor();
      },
    ],
    [
      "a stretch of a recording is coded on its wave",
      async (k) => {
        await k.source("bench");
        const wave = k.page.getByRole("slider", { name: "Position in the recording" });
        await wave.waitFor();
        await wait(600);
        const total = (await open(k, "bench")).source.durationMs;
        const b = await wave.boundingBox();
        await k.page.mouse.move(b.x + b.width * 0.25, b.y + 15);
        await k.page.mouse.down();
        await k.page.mouse.move(b.x + b.width * 0.5, b.y + 15, { steps: 6 });
        await k.page.mouse.up();
        await k.page.evaluate(() => document.activeElement?.blur());
        await pickCode(k, "Birds");
        const v = await open(k, "bench");
        const s = v.selections[0];
        assert.ok(
          Math.abs(s.t1 - total * 0.25) < total * 0.02 && Math.abs(s.t2 - total * 0.5) < total * 0.02,
        );
      },
    ],
    [
      "it plays, and the keys work",
      async (k) => {
        await k.button("Play").click();
        await k.button("Pause").waitFor();
        await wait(700);
        await k.button("Pause").click();
        const at = () => k.page.evaluate(() => document.querySelector("video").currentTime);
        assert.ok((await at()) > 0.2);
        await k.page.keyboard.press("Control+ArrowLeft");
        await wait(200);
        assert.equal(await at(), 0);
      },
    ],
    [
      "a transcript follows the recording",
      async (k) => {
        pick(files("talk.srt"));
        await k.button("Add a transcript file…").click();
        await k.page.locator(".cm-content").waitFor();
        const v = await open(k, "bench");
        assert.equal(v.text, "Sana: The bench was empty.\nSana: Then the children came.");
        assert.deepEqual(
          v.sync.map((x) => [x.pos, x.ms]),
          [
            [0, 500],
            [26, 2000],
            [27, 2500],
            [56, 5000],
          ],
        );
        await k.mark("children");
        await pickCode(k, "Visitors");
        await k.view("Quotes");
        const q = (
          await k.call("retrieve", {
            query: {
              any: [],
              all: [],
              none: [],
              near: [],
              nearBy: "line",
              nearWords: 0,
              subcodes: true,
              shared: false,
              text: "children",
              examples: false,
              filter: { sources: [], groups: [], cases: [], users: [], attributes: [] },
            },
          })
        )[0];
        // The time of a word lies between the marks around it.
        assert.ok(q.timeMs > 2500 && q.timeMs < 5000);
        await k.page.getByRole("article").filter({ hasText: "children" }).getByRole("button").first().click();
        await wait(500);
        assert.ok(
          Math.abs((await k.page.evaluate(() => document.querySelector("video").currentTime)) - 2.5) < 0.1,
        );
        await k.undo();
      },
    ],
    [
      "film is shown with its length",
      async (k) => {
        await k.source("walk");
        const video = k.page.locator("video");
        await video.waitFor();
        await wait(800);
        const v = await k.page.evaluate(() => {
          const e = document.querySelector("video");
          return [e.videoWidth, e.readyState, getComputedStyle(e).display];
        });
        assert.ok(v[0] > 0 && v[1] >= 1 && v[2] !== "none", String(v));
        assert.ok((await open(k, "walk")).source.durationMs > 0);
      },
    ],
    [
      "a missing file is explained and can be found again",
      async (k) => {
        const p = await k.project();
        const folder = resolve(dir, "media/projects", p.id, "files");
        const s = p.sources.find((x) => x.name === "garden");
        rmSync(
          resolve(
            folder,
            readdirSync(folder).find((f) => f.includes(s.id) || f === s.file),
          ),
        );
        await k.page.reload();
        await k.source("garden");
        await k.page.getByText("This picture cannot be shown").waitFor();
        pick(files("garden.jpg"));
        await k.page.getByRole("option", { name: /garden/ }).click({ button: "right" });
        await k.item("Find the file again…").click();
        await k.page.locator("[data-drop=page] img").waitFor();
        assert.equal((await open(k, "garden")).codings.length, 1);
      },
    ],
  ],
  { expected: ["Failed to load resource"] },
);
process.exit(failed ? 1 : 0);
