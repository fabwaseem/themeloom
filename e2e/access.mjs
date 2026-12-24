// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// The main job with the keyboard alone, and what Windows high contrast leaves visible.
import assert from "node:assert/strict";
import { out, suite, wait } from "./kit.mjs";

const focus = (k) =>
  k.page.evaluate(() => {
    const e = document.activeElement;
    const s = getComputedStyle(e);
    return {
      name: e.getAttribute("aria-label") || e.textContent?.trim().slice(0, 40) || e.tagName,
      role: e.getAttribute("role") ?? e.tagName.toLowerCase(),
      ring: s.outlineStyle !== "none" && Number.parseFloat(s.outlineWidth) >= 2,
      field: /INPUT|TEXTAREA|SELECT/.test(e.tagName) || e.isContentEditable || e.matches(".cm-content"),
    };
  });
/** Presses Tab until the wanted control has the focus. Every stop must show a ring. */
const tabTo = async (k, name, max = 60) => {
  for (let i = 0; i < max; i++) {
    await k.page.keyboard.press("Tab");
    const f = await focus(k);
    // After the last control the focus passes through the window itself.
    if (f.role !== "body") assert.ok(f.ring || f.field, `No ring on ${f.role} “${f.name}”`);
    if (name.test(f.name)) return f;
  }
  throw new Error(`Tab never reaches ${name}`);
};

const failed = await suite("access", [
  [
    "start: the sample opens with Tab and Enter",
    async (k) => {
      await k.button("Open the sample study").first().waitFor();
      await tabTo(k, /^Open the sample study/);
      await k.page.keyboard.press("Enter");
      await k.page.locator(".cm-content").waitFor({ timeout: 30_000 });
    },
  ],
  [
    "a passage is marked, coded under a heading and undone without a mouse",
    async (k) => {
      const { keyboard } = k.page;
      await k.page.keyboard.press("Control+1");
      await tabTo(k, /^Interview 1 Marta/);
      await keyboard.press("ArrowDown");
      await k.page.locator('.cm-content[aria-label="Text of Interview 2 Joris"]').waitFor();
      await tabTo(k, /^Text of Interview 2/);
      await keyboard.press("Control+Home");
      await keyboard.press("ArrowDown");
      await keyboard.press("Home");
      for (let i = 0; i < 3; i++) await keyboard.press("Control+Shift+ArrowRight");
      const n = (await k.project()).sources[1].codings;
      await keyboard.type("belo");
      const first = k.page.locator("#picker [role=option]").first();
      await first.waitFor();
      assert.match(await first.innerText(), /^Belonging/);
      await keyboard.press("Enter");
      await wait(500);
      assert.equal((await k.project()).sources[1].codings, n + 1);
      await keyboard.press("Control+z");
      await wait(400);
      assert.equal((await k.project()).sources[1].codings, n);
      assert.ok(
        await k.page.evaluate(() =>
          [...document.querySelectorAll("[role=status],[aria-live]")].some((e) =>
            /^Undid/.test(e.textContent),
          ),
        ),
        "The undo is not announced",
      );
    },
  ],
  [
    "a quote is weighed for a finding without a mouse",
    async (k) => {
      const { keyboard } = k.page;
      await keyboard.press("Control+8");
      await k.page.locator("[data-quote]").first().waitFor();
      await k.page.locator("[data-quote]").first().focus();
      const before = (await k.project()).evidence.filter((e) => e.stance === "against").length;
      await keyboard.press("a");
      await wait(400);
      assert.equal((await k.project()).evidence.filter((e) => e.stance === "against").length, before + 1);
      await keyboard.press("Control+z");
    },
  ],
  [
    "a dialog keeps the focus and gives it back",
    async (k) => {
      await k.view("Codebook");
      await k.button("Save as…").focus();
      await k.page.keyboard.press("F1");
      await k.dialog().waitFor();
      for (let i = 0; i < 4; i++) {
        await k.page.keyboard.press("Tab");
        assert.ok(await k.page.evaluate(() => !!document.activeElement.closest("[role=dialog]")));
      }
      await k.page.keyboard.press("Escape");
      await k.dialog().waitFor({ state: "detached" });
      await wait(200);
      assert.match((await focus(k)).name, /Save as/);
    },
  ],
  [
    "high contrast keeps choices, codes and stripes visible",
    async (k) => {
      await k.page.emulateMedia({ forcedColors: "active", reducedMotion: "reduce" });
      await k.view("Read");
      await k.source("Interview 1 Marta");
      await wait(400);
      const seen = await k.page.evaluate(() => {
        const row = document.querySelector('.row[aria-selected="true"]');
        const other = document.querySelector('.row[aria-selected="false"]');
        const cv = document.querySelector("canvas");
        const d = cv.getContext("2d").getImageData(0, 0, cv.width, cv.height).data;
        let colours = 0;
        for (let i = 0; i < d.length; i += 400)
          if (d[i + 3] > 200 && Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]) > 40)
            colours++;
        return [getComputedStyle(row).backgroundColor !== getComputedStyle(other).backgroundColor, colours];
      });
      assert.ok(seen[0], "The chosen row looks like the others");
      assert.ok(seen[1] > 5, "The stripes are gone");
      await k.page.screenshot({ path: out("contrast.png") });
      await k.view("Findings");
      await wait(400);
      await k.page.screenshot({ path: out("contrast-findings.png") });
      await k.page.emulateMedia({ forcedColors: "none" });
    },
  ],
]);
process.exit(failed ? 1 : 0);
