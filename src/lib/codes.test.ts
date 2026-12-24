// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { flat, lanes, match, pathOf, tree, under } from "./codes";
import type { Code, CodeSet } from "./ipc";

const code = (id: string, name: string, parentId: string | null = null) =>
  ({ id, name, parentId, colour: "#000", codable: true }) as Code;
const codes = [code("w", "Work"), code("s", "Skill", "w"), code("f", "First skill", "s"), code("t", "Talk")];

test("tree order, folding and paths", () => {
  expect(flat(tree(codes)).map((n) => n.code.id)).toEqual(["w", "s", "f", "t"]);
  expect(flat(tree(codes), new Set(["w"])).map((n) => n.code.id)).toEqual(["w", "t"]);
  expect([...under(codes, "w")]).toEqual(["w", "s", "f"]);
  expect(pathOf(codes, "f")).toEqual(["Work", "Skill", "First skill"]);
});

test("lanes stand together by theme and leave out unused codes", () => {
  const sets = [
    { id: "x", name: "Slow", kind: "theme", members: [{ kind: "code", id: "f" }] },
    { id: "y", name: "Unused", kind: "theme", members: [{ kind: "code", id: "w" }] },
  ] as CodeSet[];
  const l = lanes(codes, sets, new Set(["s", "f", "t"]));
  expect(l.lanes.map((x) => x.code.id)).toEqual(["f", "s", "t"]);
  expect(l.themes).toEqual([
    { id: "x", name: "Slow", from: 0, to: 0 },
    { id: null, name: "Not in a theme", from: 1, to: 2 },
  ]);
});

test("typing finds the closest code first", () => {
  expect(match(codes, "ski").map((c) => c.id)).toEqual(["s", "f"]);
  expect(match(codes, "zzz")).toEqual([]);
});

test("a code is found although its heading is not in the list", () => {
  const some = codes.filter((c) => c.id !== "w");
  expect(match(some, "").map((c) => c.id)).toEqual(["s", "f", "t"]);
  expect(match(some, "skill").map((c) => c.id)).toEqual(["s", "f"]);
});
