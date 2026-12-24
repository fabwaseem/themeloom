// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Shared helpers: small steps a person would take, and direct looks at what was stored.
import { existsSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { dir, launch, pick, root, serve, stopServing } from "./app.mjs";

export { dir, pick, root };
export const wait = (ms) => new Promise((r) => setTimeout(r, ms));
export const files = (n) => resolve(root, ".fixtures/files", n);
export const out = (n) => {
  mkdirSync(resolve(dir, "out"), { recursive: true });
  return resolve(dir, "out", n);
};
export const SHOTS = resolve(root, ".fixtures/screens");

export function kit(app) {
  const { page } = app;
  const k = {
    page,
    app,
    /** Asks the Rust side directly. A refusal becomes an error with its sentence. */
    call: async (cmd, args) => {
      const [ok, value] = await page.evaluate(
        ([c, a]) =>
          window.__TAURI_INTERNALS__.invoke(c, a).then(
            (v) => [true, v],
            (e) => [false, e?.message ?? String(e)],
          ),
        [cmd, args],
      );
      if (!ok) throw new Error(value);
      return value;
    },
    project: () => k.call("project_view"),
    button: (name, o = {}) => page.getByRole("button", { name, ...o }),
    dialog: () => page.getByRole("dialog").last(),
    item: (name) => page.getByRole("menuitem", { name, exact: true }),
    choice: (text) => page.locator("[role=radiogroup] label").filter({ hasText: text }).first(),
    view: (name) => page.getByRole("navigation", { name: "Views" }).getByRole("button", { name }).click(),
    tab: (name) => page.getByRole("tab", { name }).click(),
    status: () => page.getByRole("contentinfo").innerText(),
    source: async (name) => {
      await page.getByRole("listbox", { name: "Sources" }).getByRole("option", { name }).first().click();
      await wait(250);
    },
    /** Waits until the work in the status bar is over. */
    done: async () => {
      await wait(150);
      await page
        .getByRole("contentinfo")
        .getByRole("button", { name: "Cancel" })
        .waitFor({ state: "detached", timeout: 60_000 });
    },
    code: (name) =>
      page.getByRole("treeitem", {
        name: new RegExp(`^${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(,|$)`),
      }),
    stored: async (sourceName) => {
      const p = await k.project();
      const s = p.sources.find((x) => x.name === sourceName);
      const v = await k.call("source_view", { id: s.id });
      const points = [...(v.text ?? "")];
      return {
        id: s.id,
        view: v,
        /** Every coding as [code, quoted words]. */
        quotes: v.codings.map((c) => {
          const sel = v.selections.find((x) => x.id === c.selectionId);
          return [p.codes.find((x) => x.id === c.codeId).name, points.slice(sel.start, sel.end).join("")];
        }),
      };
    },
    /** Screen places of the first letter and the last letter of some words. */
    where: (words, nth = 0) =>
      page.evaluate(
        ([w, n]) => {
          const root = document.querySelector(".cm-content");
          const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
          const nodes = [];
          let text = "";
          while (walk.nextNode()) {
            const line = walk.currentNode.parentElement.closest(".cm-line");
            if (nodes.length && nodes.at(-1).line !== line) text += "\n";
            nodes.push({ node: walk.currentNode, at: text.length, line });
            text += walk.currentNode.data;
          }
          let i = -1;
          for (let k = 0; k <= n; k++) i = text.indexOf(w, i + 1);
          if (i < 0) return null;
          const spot = (p) => {
            const x = nodes.findLast((y) => y.at <= p);
            return [x.node, p - x.at];
          };
          const r = document.createRange();
          r.setStart(...spot(i));
          const [e, o] = spot(i + w.length - 1);
          r.setEnd(e, o + 1);
          const b = [...r.getClientRects()].filter((x) => x.width > 0);
          const [f, l] = [b[0], b.at(-1)];
          return { x1: f.left + 0.5, y1: f.top + f.height / 2, x2: l.right - 0.5, y2: l.top + l.height / 2 };
        },
        [words, nth],
      ),
    /** Marks words in the text with the mouse. */
    mark: async (words, nth = 0) => {
      const r = await k.where(words, nth);
      if (!r) throw new Error(`“${words}” is not on the screen.`);
      await page.mouse.move(r.x1, r.y1);
      await page.mouse.down();
      await page.mouse.move((r.x1 + r.x2) / 2, r.y1, { steps: 3 });
      await page.mouse.move(r.x2 + 1, r.y2, { steps: 5 });
      await page.mouse.up();
      await wait(60);
    },
    drag: async (from, to) => {
      const a =
        from.x === undefined
          ? await from.boundingBox().then((b) => ({ x: b.x + 60, y: b.y + b.height / 2 }))
          : from;
      const b =
        to.x === undefined
          ? await to.boundingBox().then((b) => ({ x: b.x + 60, y: b.y + b.height / 2 }))
          : to;
      await page.mouse.move(a.x, a.y);
      await page.mouse.down();
      await page.mouse.move(a.x + 12, a.y + 4, { steps: 3 });
      await page.mouse.move(b.x, b.y, { steps: 8 });
      await wait(60);
      await page.mouse.up();
      await wait(250);
    },
    undo: async () => {
      await page.keyboard.press("Control+z");
      await wait(250);
    },
    sample: async () => {
      if (await page.locator(".cm-content").count()) return;
      await page.getByRole("button", { name: "Open the sample study" }).first().click();
      await page.locator(".cm-content").waitFor({ timeout: 30_000 });
      await k.done();
    },
    newProject: async (name) => {
      if (await page.getByRole("navigation", { name: "Views" }).count()) {
        await page.getByRole("banner").getByRole("button").first().click();
        await k.item("All projects").click();
      }
      await page.getByRole("button", { name: "New project" }).first().click();
      await k.dialog().getByLabel("Name", { exact: true }).fill(name);
      const me = k.dialog().getByLabel(/your name/i);
      if (await me.count()) await me.fill("Test Coder");
      await k.button("Create project").click();
      await page.getByRole("navigation", { name: "Views" }).waitFor();
      await wait(200);
    },
    add: async (...names) => {
      pick(names.map(files).join("\n"));
      await page.keyboard.press("Control+o");
      await k.done();
      await wait(300);
    },
    exists: existsSync,
  };
  return k;
}

/** Runs named tests one after the other in one window. Returns the number that failed. */
export async function suite(name, tests, options = {}) {
  const only = process.argv.slice(2).find((a) => !a.startsWith("--"));
  await serve();
  let app = await launch({ folder: name, ...options });
  const k = kit(app);
  await k.page.setViewportSize({ width: 1440, height: 900 });
  k.swap = (a) => {
    app = a;
  };
  k.restart = async (o = {}) => {
    await app.close();
    app = await launch({ folder: name, ...options, ...o, fresh: false });
    Object.assign(k, kit(app), { restart: k.restart });
    await k.page.setViewportSize({ width: 1440, height: 900 });
  };
  let failed = 0;
  for (const [title, go] of tests) {
    if (only && !title.toLowerCase().includes(only.toLowerCase()) && !title.startsWith("start:")) continue;
    const t = Date.now();
    try {
      await go(k);
      console.log(`ok    ${name}: ${title} (${Date.now() - t} ms)`);
    } catch (e) {
      failed++;
      console.log(
        `FAIL  ${name}: ${title}\n      ${String(e.message ?? e)
          .split("\n")
          .slice(0, 14)
          .join("\n      ")}`,
      );
      await k.page.screenshot({ path: out(`fail-${name}-${failed}.png`) }).catch(() => {});
      await k.page.keyboard.press("Escape").catch(() => {});
      await k.page.keyboard.press("Escape").catch(() => {});
    }
  }
  const bad = k.app.problems.filter((p) => !(options.expected ?? []).some((e) => p.includes(e)));
  if (bad.length) {
    failed++;
    console.log(
      `FAIL  ${name}: the console must stay clean\n      ${[...new Set(bad)].slice(0, 6).join("\n      ").slice(0, 1500)}`,
    );
  }
  await app.close().catch((e) => {
    failed++;
    console.log(`FAIL  ${name}: ${e.message}`);
  });
  stopServing();
  return failed;
}
