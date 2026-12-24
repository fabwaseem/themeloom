// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Runs a snippet file against the open test copy: node e2e/attach.mjs file.mjs
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";

const browser = await chromium.connectOverCDP("http://127.0.0.1:9341");
const page = browser
  .contexts()[0]
  .pages()
  .find((p) => p.url().includes("1441"));
page.setDefaultTimeout(5000);
page.on("console", (m) => m.type() === "error" && console.log("ERR", m.text().slice(0, 400)));
page.on("pageerror", (e) => console.log("PAGE", String(e).slice(0, 600)));
const { default: f } = await import(pathToFileURL(resolve(process.argv[2])).href);
try {
  await f(page);
} catch (e) {
  console.log("FAIL", String(e).slice(0, 900));
  await page.screenshot({ path: resolve(process.argv[2], "../fail.png") });
}
process.exit(0);
