// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { keysFor } from "./platform";

test("shortcuts are written the way each system writes them", () => {
  expect(keysFor("Ctrl+K", false)).toBe("Ctrl+K");
  expect(keysFor("Ctrl+K", true)).toBe("⌘K");
  expect(keysFor("Ctrl+Z / Ctrl+Y", true)).toBe("⌘Z / ⇧⌘Z");
  expect(keysFor("Ctrl+M", true)).toBe("⇧⌘M");
  expect(keysFor("F8 / Shift+F8", true)).toBe("F8 / ⇧F8");
});
