// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { clock, percent, plural, short, when } from "./format";

test("times are written as on a player", () => {
  expect(clock(0)).toBe("0:00");
  expect(clock(61_900)).toBe("1:01");
  expect(clock(3_725_450, true)).toBe("1:02:05.4");
  expect(clock(-5)).toBe("0:00");
});

test("numbers, plurals and short words", () => {
  expect(plural(1, "quote")).toBe("1 quote");
  expect(plural(0, "quote")).toBe("0 quotes");
  expect(plural(2, "memory", "memories")).toBe("2 memories");
  expect(percent(0.126)).toBe("13%");
  expect(short("a long sentence", 7)).toBe("a long…");
  expect(when("nonsense")).toBe("");
});
