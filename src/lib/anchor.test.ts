// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { trimmed, Units, whole } from "./anchor";

test("positions survive the trip between units and code points", () => {
  const text = "a🧵b\n👩‍👩‍👧 née 𝔘 end";
  const u = new Units(text);
  const chars = [...text];
  expect(u.points).toBe(chars.length);
  let unit = 0;
  chars.forEach((c, point) => {
    expect(u.toUnit(point)).toBe(unit);
    expect(u.toPoint(unit)).toBe(point);
    unit += c.length;
  });
  expect(u.toUnit(chars.length)).toBe(text.length);
  expect(u.slice(1, 3)).toBe("🧵b");
});

test("ranges never cut a visible character", () => {
  const text = "x👩‍👩‍👧y e\u0301z";
  expect(whole(text, 3, 5)).toEqual([1, 9]);
  const e = text.indexOf("e");
  expect(whole(text, e, e + 1)).toEqual([e, e + 2]);
  expect(whole(text, 0, 1)).toEqual([0, 1]);
});

test("space around a passage is dropped", () => {
  expect(trimmed("  a b \n", 0, 7)).toEqual([2, 5]);
  expect(trimmed("   ", 0, 3)).toEqual([3, 3]);
});
