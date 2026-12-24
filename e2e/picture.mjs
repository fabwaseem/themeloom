// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Takes a picture of a page that Themeloom wrote. Usage: node e2e/picture.mjs page.html out.png [light|dark] [width] [height]
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "@playwright/test";

const [file, out, colorScheme = "light", width = "1100", height = "1500"] = process.argv.slice(2);
const b = await chromium.launch({ channel: "msedge" });
const p = await b.newPage({ viewport: { width: +width, height: +height }, colorScheme });
await p.goto(pathToFileURL(resolve(file)).href);
for (const d of (await p.locator("details").all()).slice(0, 1)) await d.evaluate((e) => (e.open = true));
await p.screenshot({ path: out });
await b.close();
