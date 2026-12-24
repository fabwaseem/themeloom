// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Runs every suite, one after the other, because they share one debugging port.
// Usage: node e2e/run.mjs [suite ...]
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

const ALL = [
  "texts",
  "sample",
  "findings",
  "exchange",
  "media",
  "suggest",
  "recover",
  "access",
  "sizes",
  "large",
];
const names = process.argv.slice(2).length ? process.argv.slice(2) : ALL;
let bad = 0;
for (const n of names) {
  const r = spawnSync(process.execPath, [resolve(import.meta.dirname, `${n}.mjs`)], { stdio: "inherit" });
  if (r.status) bad++;
}
console.log(bad ? `${bad} of ${names.length} suites failed.` : `All ${names.length} suites passed.`);
process.exit(bad ? 1 : 0);
