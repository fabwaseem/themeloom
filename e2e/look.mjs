// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Pictures for looking at while working. Usage: node e2e/look.mjs [light|dark] [width] [height]
import { writeFileSync } from "node:fs";
import { launch, serve, stopServing } from "./app.mjs";
import { CHAPTER } from "./chapter.mjs";
import { kit, out, pick, wait } from "./kit.mjs";

const [scheme = "light", width = "1440", height = "900"] = process.argv.slice(2);
await serve();
const app = await launch({ folder: "look" });
const k = kit(app);
await k.page.setViewportSize({ width: +width, height: +height });
await k.page.emulateMedia({ colorScheme: scheme });
const shot = async (n) => {
  await wait(350);
  await k.page.screenshot({ path: out(`${n}-${scheme}-${width}.png`) });
};
await k.sample();
await k.view("Findings");
await k.page.locator("[data-quote]").first().waitFor();
await shot("findings");
await k.tab("Check a manuscript");
await shot("draft-empty");
writeFileSync(out("chapter.txt"), CHAPTER);
pick(out("chapter.txt"));
await k.button("Choose a manuscript…").click();
await k.done();
await shot("draft");
await k.tab("Decisions");
await shot("decisions");
await k.button("Evidence pack…").click();
await shot("pack");
await k.page.keyboard.press("Escape");
await k.view("Analysis");
await k.tab("New codes");
await shot("growth");
await k.view("Codebook");
await k.code("Loneliness eased").click();
await shot("codebook");
await app.close();
stopServing();
