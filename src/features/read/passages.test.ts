// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import type { Selection } from "@/lib/ipc";
import { type Passage, step } from "./passages";

const at = (id: string, start: number, end: number) =>
  ({ sel: { id, start, end } as Selection, codes: [] }) as Passage;

test("the next passage follows the text, the longer one first, and goes round", () => {
  const list = [at("late", 50, 60), at("short", 5, 9), at("long", 5, 30)];
  const id = (from: string | null, d: 1 | -1) => (step(list, from, d) as unknown as Selection).id;
  expect(id(null, 1)).toBe("long");
  expect(id("long", 1)).toBe("short");
  expect(id("short", 1)).toBe("late");
  expect(id("late", 1)).toBe("long");
  expect(id("long", -1)).toBe("late");
});
