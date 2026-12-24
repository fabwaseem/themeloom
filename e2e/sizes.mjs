// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Opens every screen and dialog in both themes and at every size, and looks for clipped or
// hidden controls and for accessibility faults (axe, WCAG 2.2 AA). With --shots it also
// puts pictures into .fixtures/screens.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { launch, serve, stopServing } from "./app.mjs";
import { CHAPTER } from "./chapter.mjs";
import { kit, out, pick, SHOTS, wait } from "./kit.mjs";

const axe = readFileSync(createRequire(import.meta.url).resolve("axe-core/axe.min.js"), "utf8");
const shots = process.argv.includes("--shots");
const only = process.argv.slice(2).find((a) => !a.startsWith("--"));
// 960 × 600 is what a 1440 × 900 screen leaves at 150 percent.
const SIZES = [
  [960, 600],
  [1024, 700],
  [1440, 900],
  [2560, 1440],
];
const settings = (k, page) => async () => {
  await k.page.keyboard.press("Control+,");
  await k.dialog().getByRole("button", { name: page, exact: true }).click();
};
const project = (k, item) => async () => {
  await k.page.getByRole("banner").getByRole("button").first().click();
  await k.item(item).click();
};
const analysis = (k, tab) => async () => {
  await k.view("Analysis");
  await k.tab(tab);
  await wait(250);
};
const desk = (k, tab) => async () => {
  await k.view("Findings");
  await k.tab(tab);
};
const SCREENS = (k) => ({
  read: async () => {
    await k.view("Read");
    await k.source("Interview 1 Marta");
    await k.page.locator(".cm-content").waitFor();
  },
  "read-passage": async () => {
    await k.page.getByText("I came because the house").first().click();
    await wait(200);
  },
  "read-coding": async () => {
    await k.mark("hook with my name");
    await k.page.keyboard.type("be");
    await wait(300);
  },
  recording: async () => {
    await k.page.keyboard.press("Escape");
    await k.page.keyboard.press("Escape");
    await k.source("Interview 6");
    await wait(500);
  },
  picture: async () => {
    await k.source("Floor plan");
    await wait(300);
  },
  pdf: async () => {
    await k.source("Handbook");
    await wait(900);
  },
  suggestions: async () => {
    await k.source("Interview 2");
    await k.button("Suggest", { exact: true }).click();
  },
  codebook: async () => {
    await k.button("Close suggestions").click();
    await k.view("Codebook");
    await k.code("Loneliness eased").click();
  },
  quotes: async () => {
    await k.view("Quotes");
    await k.page.locator("article").first().waitFor();
  },
  cases: () => k.view("Cases"),
  memos: () => k.view("Memos"),
  "codes-by-case": analysis(k, "Codes by case"),
  "codes-together": analysis(k, "Codes together"),
  words: analysis(k, "Words"),
  "in-context": async () => {
    await analysis(k, "In context")();
    await k.page
      .getByRole("main")
      .getByRole("searchbox")
      .or(k.page.getByRole("main").getByRole("textbox"))
      .first()
      .fill("cellar");
    await wait(400);
  },
  "new-codes": analysis(k, "New codes"),
  agreement: analysis(k, "Agreement"),
  themes: () => k.view("Themes"),
  findings: async () => {
    await desk(k, "Findings and evidence")();
    await k.page.locator("[data-quote]").first().waitFor();
  },
  manuscript: async () => {
    await desk(k, "Check a manuscript")();
    if (await k.button("Choose a manuscript…").count()) {
      writeFileSync(out("chapter.txt"), CHAPTER);
      pick(out("chapter.txt"));
      await k.button("Choose a manuscript…").click();
      await k.done();
    }
  },
  decisions: desk(k, "Decisions"),
  "evidence-pack": () => k.button("Evidence pack…").click(),
  "go-to-anything": () => k.page.keyboard.press("Control+k"),
  shortcuts: () => k.page.keyboard.press("F1"),
  backups: project(k, "Backups…"),
  colleague: project(k, "Add a colleague's coding…"),
  "settings-appearance": settings(k, "Appearance"),
  "settings-coders": settings(k, "Project and coders"),
  "settings-suggestions": settings(k, "Suggestions"),
  "settings-data": settings(k, "Your data"),
  "settings-about": settings(k, "About"),
  projects: async () => {
    await project(k, "All projects")();
    await k.page.getByRole("heading", { name: "Projects" }).waitFor();
  },
  "new-project": () => k.button("New project").click(),
});

const clipped = (page) =>
  page.evaluate(() => {
    const found = [];
    const top = [...document.querySelectorAll('[role="dialog"]')].at(-1) ?? document.body;
    const name = (e) => (e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 50);
    const scrolls = (e) => {
      for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
        const s = getComputedStyle(p);
        if (/auto|scroll/.test(s.overflowX + s.overflowY)) return true;
      }
      return false;
    };
    for (const e of top.querySelectorAll(
      "button, input, select, textarea, label, h1, h2, h3, p, dt, dd, th, [role=tab], span",
    )) {
      const r = e.getBoundingClientRect();
      if (!r.width || !r.height || e.closest(".sr-only, .cm-editor, .paper, svg")) continue;
      const s = getComputedStyle(e);
      if (s.visibility !== "visible" || s.writingMode.startsWith("vertical")) continue;
      if ((r.right > innerWidth + 1 || r.bottom > innerHeight + 1 || r.left < -1) && !scrolls(e))
        found.push(`outside the window: ${name(e)}`);
      const wide = e.scrollWidth > e.clientWidth + 1 && e.clientWidth > 0;
      if (
        wide &&
        s.overflowX !== "visible" &&
        s.textOverflow !== "ellipsis" &&
        s.webkitLineClamp === "none" &&
        !/INPUT|SELECT|TEXTAREA/.test(e.tagName)
      )
        found.push(`cut off: ${name(e)}`);
      if (e.tagName === "BUTTON" && wide && s.overflowX === "visible") found.push(`spills out: ${name(e)}`);
      if (e.tagName === "BUTTON" && !e.closest("[role=tree], .cm-editor")) {
        // Neighbours must not lie on top of each other.
        const m = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
        if (
          m &&
          !e.contains(m) &&
          !m.contains(e) &&
          !scrolls(e) &&
          !m.closest("[role=dialog], [data-base-ui-inert]") &&
          top === document.body
        )
          found.push(`covered: ${name(e)}`);
      }
    }
    if (document.documentElement.scrollWidth > innerWidth) found.push("the page scrolls sideways");
    return [...new Set(found)];
  });
const faults = (page) =>
  page.evaluate(async () => {
    const r = await window.axe.run(document, {
      runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
      // The parts of a window are not a web page's landmarks.
      rules: { region: { enabled: false }, "page-has-heading-one": { enabled: false } },
    });
    // A code is announced as "Pride, 10 codings" with its key as a shortcut. The rule wants the
    // bare digits of the key and the count, which nobody would understand when read aloud.
    for (const v of r.violations)
      if (v.id === "label-content-name-mismatch")
        v.nodes = v.nodes.filter((n) => !n.html.includes('role="treeitem"'));
    return r.violations
      .filter((v) => v.nodes.length)
      .map(
        (v) =>
          `${v.id} (${v.impact}): ${v.nodes.length}× ${v.nodes
            .slice(0, 3)
            .map((n) => n.html.slice(0, 150))
            .join(" ;; ")} | ${v.nodes[0].any[0]?.message ?? v.nodes[0].failureSummary?.slice(0, 140) ?? ""}`,
      );
  });

await serve();
const app = await launch({ folder: "sizes" });
process.on("uncaughtException", (e) => {
  console.log(String(e));
  app.child.kill();
  stopServing();
  process.exit(1);
});
const k = kit(app);
const { page } = k;
let bad = 0;
const seen = new Map();
const tell = (where, list) => {
  for (const f of list) {
    bad++;
    const cause = f.replace(/\d+×/, "").replace(/id="[^"]*"/g, "");
    if (!seen.has(cause)) seen.set(cause, []);
    seen.get(cause).push(where);
  }
};
if (shots) mkdirSync(SHOTS, { recursive: true });
await page.evaluate(axe);
let looked = 0;
const look = async (name) => {
  for (const scheme of ["light", "dark"]) {
    await page.emulateMedia({ colorScheme: scheme, reducedMotion: "reduce" });
    if (scheme === "light")
      for (const [width, height] of SIZES) {
        await page.setViewportSize({ width, height });
        await wait(140);
        tell(`${name} ${width}`, await clipped(page));
        looked++;
      }
    await page.setViewportSize({ width: 1440, height: 900 });
    await wait(200);
    tell(`${name} ${scheme}`, await faults(page));
    if (shots) {
      await page.screenshot({ path: resolve(SHOTS, `${name}-${scheme}.png`) });
      if (["read", "findings", "manuscript", "codes-by-case"].includes(name)) {
        await page.setViewportSize({ width: 1024, height: 700 });
        await wait(150);
        await page.screenshot({ path: resolve(SHOTS, `${name}-${scheme}-1024.png`) });
        await page.setViewportSize({ width: 1440, height: 900 });
      }
    }
  }
  await page.emulateMedia({ colorScheme: "light", reducedMotion: "reduce" });
};
await page.setViewportSize({ width: 1440, height: 900 });
if (!only) await look("welcome");
await k.sample();
await page.evaluate(axe);
for (const [name, open] of Object.entries(SCREENS(k))) {
  if (only && !name.includes(only)) continue;
  try {
    await open();
    await wait(200);
    await look(name);
    if (await page.getByRole("dialog").count()) {
      await page.keyboard.press("Escape");
      await wait(200);
    }
  } catch (e) {
    tell(name, [`could not be opened: ${String(e.message).split("\n")[0]}`]);
    await page.screenshot({ path: out(`fail-sizes-${name}.png`) });
    await page.keyboard.press("Escape");
  }
}
await app.close().catch((e) => tell("close", [e.message]));
stopServing();
for (const [cause, where] of seen) console.log(`${cause}\n      in ${where.join(", ")}`);
console.log(
  bad
    ? `FAIL  sizes: ${bad} faults in ${looked} looks`
    : `ok    sizes: ${looked} looks at every screen, no faults`,
);
process.exit(bad ? 1 : 0);
