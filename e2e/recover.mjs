// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// No finished work may be lost when the page or the whole app dies.
import assert from "node:assert/strict";
import { chromium } from "@playwright/test";
import { suite, wait } from "./kit.mjs";

const codes = async (k) => (await k.project()).codes.map((c) => c.name);
const add = (k, name) => k.call("mutate", { op: { op: "createCode", name, parentId: null, colour: null } });

const failed = await suite("recover", [
  [
    "a crash of the page brings the same project back by itself",
    async (k) => {
      await k.sample();
      await k.view("Quotes");
      await add(k, "Before the crash");
      const cdp = await k.page.context().newCDPSession(k.page);
      cdp.send("Page.crash").catch(() => {});
      await wait(2500);
      const browser = await chromium.connectOverCDP("http://127.0.0.1:9341");
      const back = () =>
        browser
          .contexts()[0]
          .pages()
          .find((p) => p.url().includes(":1441"));
      // A busy computer needs longer to bring the page back.
      for (let i = 0; i < 40 && !back(); i++) await wait(500);
      const page = back();
      await page.getByRole("button", { name: "Start over" }).first().waitFor({ timeout: 15000 });
      const names = await page.evaluate(async () =>
        (await window.__TAURI_INTERNALS__.invoke("project_view")).codes.map((c) => c.name),
      );
      assert.ok(names.includes("Before the crash"));
      k.app.child.kill();
      k.app.close = async () => {};
      await wait(1500);
    },
  ],
  [
    "ending the app without warning loses nothing",
    async (k) => {
      await k.restart();
      assert.ok((await codes(k)).includes("Before the crash"));
      await add(k, "Before the power cut");
      k.app.child.kill();
      k.app.close = async () => {};
      await wait(1500);
      await k.restart();
      assert.ok((await codes(k)).includes("Before the power cut"));
    },
  ],
]);
process.exit(failed ? 1 : 0);
