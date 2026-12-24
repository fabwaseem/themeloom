// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Taking work in and out: REFI-QDA projects and codebooks, a colleague's coding, backups,
// removed projects, a crash in the middle of work, and refusing what is not a project.
import assert from "node:assert/strict";
import { statSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { launch } from "./app.mjs";
import { kit, out, pick, root, suite, wait } from "./kit.mjs";

/** What a person would call their work, without the ids that differ in every copy. */
const shape = (p) => ({
  sources: p.sources.map((s) => [s.name, s.kind, s.words, s.codings]).sort(),
  codes: p.codes.map((c) => [c.name, c.colour, c.definition, c.useWhen, c.codable]).sort(),
  counts: p.codes.map((c) => [c.name, p.counts[c.id] ?? 0]).sort(),
  memos: p.memos.map((m) => [m.title, m.body, m.links.length]).sort(),
  cases: p.cases.map((c) => c.name).sort(),
  values: p.values.length,
  findings: p.findings.map((f) => [f.claim, f.reading, f.rests.length]),
  evidence: p.evidence.map((e) => [e.words, e.stance, e.note]).sort(),
});
const home = async (k) => {
  await k.page.getByRole("banner").getByRole("button").first().click();
  await k.item("All projects").click();
  await k.page.getByRole("heading", { name: "Projects" }).waitFor();
};

const failed = await suite("exchange", [
  [
    "start: a whole project goes out as .qdpx and comes back the same",
    async (k) => {
      await k.sample();
      const before = shape(await k.project());
      pick(out("whole.qdpx"));
      await k.page.getByRole("banner").getByRole("button").first().click();
      await k.item("Export for other programs (.qdpx)…").click();
      await k.done();
      await k.page.getByText("Project exported for NVivo").waitFor();
      assert.ok(statSync(out("whole.qdpx")).size > 100_000);
      await home(k);
      await k.button("Import .qdpx").click();
      await k.page.getByRole("dialog").getByText("Project imported").waitFor();
      await k.dialog().getByRole("button", { name: "Done" }).click();
      const now = await k.project();
      assert.equal(now.project.sample, false);
      assert.deepEqual(shape(now), before);
      assert.ok((await k.call("journal", { about: null })).length > 20);
    },
  ],
  [
    "a published project of another program opens with its coding",
    async (k) => {
      await home(k);
      pick(resolve(root, ".fixtures/qdpx/14010758.qdpx"));
      await k.button("Import .qdpx").click();
      await k.page.getByRole("dialog").getByText("Project imported").waitFor({ timeout: 30_000 });
      const said = await k.dialog().innerText();
      assert.match(said, /came over/);
      await k.dialog().getByRole("button", { name: "Done" }).click();
      const p = await k.project();
      assert.ok(p.sources.length > 0 && Object.values(p.counts).reduce((a, b) => a + b, 0) > 0);
      await k.view("Quotes");
      await k.page.locator("article").first().waitFor();
      await k.view("Findings");
      await k.tab("Decisions");
      await k.page
        .getByRole("main")
        .getByText(/Imported/)
        .first()
        .waitFor();
    },
  ],
  [
    "a file that is not a project is refused in plain words",
    async (k) => {
      await home(k);
      writeFileSync(out("not.qdpx"), "this is no archive");
      pick(out("not.qdpx"));
      const n = (await k.call("library")).projects.length;
      await k.button("Import .qdpx").click();
      const alert = k.page.getByRole("alert");
      await alert.waitFor();
      assert.match(await alert.innerText(), /\w+ .*\n.*\w/);
      assert.equal((await k.call("library")).projects.length, n);
      await k.button("Close message").click();
    },
  ],
  [
    "a codebook goes out as .qdc and comes into an empty project",
    async (k) => {
      await k.page
        .getByRole("button", { name: /Linden Street Repair Café/ })
        .first()
        .click();
      await k.view("Codebook");
      const codes = (await k.project()).codes.map((c) => [c.name, c.colour]).sort();
      pick(out("book.qdc"));
      await k.button("Save as…").click();
      await k.item("Codebook for other programs (.qdc)").click();
      await k.page.getByText("Codebook saved.").waitFor();
      await k.newProject("From a codebook");
      await k.view("Codebook");
      await k.button("Import .qdc…").click();
      await k.page.getByText(/28 codes added/).waitFor();
      assert.deepEqual((await k.project()).codes.map((c) => [c.name, c.colour]).sort(), codes);
      await k.undo();
      assert.equal((await k.project()).codes.length, 0);
    },
  ],
  [
    "a colleague codes a copy, and both are compared",
    async (k) => {
      await k.newProject("Together");
      await k.add("emoji.txt");
      const place = async () => (await k.project()).sources[0].id;
      const code = async (name, start, end, codeIds = []) =>
        k.call("mutate", {
          op: {
            op: "addCodings",
            place: { sourceId: await place(), start, end },
            codeIds,
            newCode: codeIds.length ? null : name,
            newParent: null,
          },
        });
      await code("Weather", 0, 10);
      const mine = await k.project();
      pick(out("mine.qdpx"));
      await k.page.keyboard.press("Control+Shift+e");
      await k.page.getByText("Project exported").first().waitFor();
      // The colleague imports it, codes under another name and sends it back.
      await home(k);
      await k.button("Import .qdpx").click();
      await k.dialog().getByRole("button", { name: "Done" }).click();
      const c = await k.call("mutate", {
        op: { op: "saveUser", user: { id: "", name: "Colleague", initials: "" } },
      });
      await k.call("mutate", { op: { op: "setCoder", userId: c.id } });
      await code("Weather", 0, 10, [mine.codes[0].id]);
      await code("Weather", 12, 20, [mine.codes[0].id]);
      pick(out("theirs.qdpx"));
      await k.page.keyboard.press("Control+Shift+e");
      await k.page.getByText("Project exported").first().waitFor();
      await home(k);
      // The older of the two is the original.
      const { projects } = await k.call("library");
      assert.equal(projects.filter((p) => p.name === "Together").length, 2);
      await k.call("open_project", { id: mine.id });
      await k.page.reload();
      await k.page.getByRole("navigation", { name: "Views" }).waitFor();
      await k.page.getByRole("banner").getByRole("button").first().click();
      await k.item("Add a colleague's coding…").click();
      await k.button("Choose their file…").click();
      await k.dialog().getByText("Coding added").waitFor();
      assert.match(await k.dialog().innerText(), /2 codings added/);
      await k.dialog().getByRole("button", { name: "Done" }).click();
      const p = await k.project();
      assert.equal(p.users.length, 2);
      assert.equal(p.counts[p.codes[0].id], 3);
      await k.view("Analysis");
      await k.tab("Agreement");
      await k.page.getByText(/kappa/i).first().waitFor();
    },
  ],
  [
    "a backup brings the earlier state back",
    async (k) => {
      const n = (await k.project()).codes.length;
      await k.page.getByRole("banner").getByRole("button").first().click();
      await k.item("Backups…").click();
      await k.button("Back up now").click();
      await k.button("Go back to this").first().waitFor();
      await k.page.keyboard.press("Escape");
      await k.call("mutate", { op: { op: "createCode", name: "Later idea", parentId: null, colour: null } });
      await k.page.getByRole("banner").getByRole("button").first().click();
      await k.item("Backups…").click();
      await k.button("Go back to this").first().click();
      await k.dialog().getByRole("button", { name: "Go back", exact: true }).click();
      await k.page.getByText("The backup is in use now.").waitFor();
      assert.equal((await k.project()).codes.length, n);
    },
  ],
  [
    "a removed project can be put back, and is deleted only after a question",
    async (k) => {
      await home(k);
      const n = (await k.call("library")).projects.length;
      await k.button("More for From a codebook").click();
      await k.item("Remove…").click();
      await k.dialog().getByRole("button", { name: "Remove", exact: true }).click();
      await k.button("Put back").first().waitFor();
      assert.equal((await k.call("library")).projects.length, n - 1);
      await k.button("Put back").first().click();
      await k.button("More for From a codebook").waitFor();
      await k.button("More for From a codebook").click();
      await k.item("Remove…").click();
      await k.dialog().getByRole("button", { name: "Remove", exact: true }).click();
      await k.button("Delete…").first().click();
      assert.match(await k.dialog().innerText(), /cannot be undone/);
      await k.dialog().getByRole("button", { name: "Delete for good" }).click();
      await wait(300);
      const l = await k.call("library");
      assert.deepEqual([l.projects.length, l.removed.length], [n - 1, 0]);
    },
  ],
  [
    "all projects leave in one archive",
    async (k) => {
      pick(out("all.zip"));
      await k.page.keyboard.press("Control+,");
      await k.dialog().getByRole("button", { name: "Your data" }).click();
      await k.button("Export all projects…").click();
      await k.page.getByText(/\d+ projects saved/).waitFor({ timeout: 40_000 });
      assert.ok(statSync(out("all.zip")).size > 200_000);
      await k.page.keyboard.press("Escape");
    },
  ],
  [
    "work survives when the program is killed",
    async (k) => {
      await k.page
        .getByRole("button", { name: /^Together/ })
        .first()
        .click();
      await k.page.getByRole("navigation", { name: "Views" }).waitFor();
      await k.call("mutate", {
        op: { op: "createCode", name: "Last thought", parentId: null, colour: null },
      });
      k.app.child.kill("SIGKILL");
      await wait(1500);
      const app = await launch({ folder: "exchange", fresh: false });
      Object.assign(k, kit(app));
      k.swap(app);
      await k.page.getByRole("navigation", { name: "Views" }).waitFor();
      assert.ok((await k.project()).codes.some((c) => c.name === "Last thought"));
    },
  ],
]);
process.exit(failed ? 1 : 0);
