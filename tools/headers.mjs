// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Checks that every hand-written source file names its licence and copyright.
// Usage: node tools/headers.mjs [--fix]
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, join, resolve } from "node:path";

const LINES = ["SPDX-License-Identifier: AGPL-3.0-only", "Copyright (C) 2026 Waseem Anjum"];
const slashes = LINES.map((l) => `// ${l}\n`).join("");
const hashes = LINES.map((l) => `# ${l}\n`).join("");
const STYLES = {
  ".rs": slashes,
  ".ts": slashes,
  ".tsx": slashes,
  ".mjs": slashes,
  ".css": `/* ${LINES[0]}\n * ${LINES[1]} */\n`,
  ".html": `<!--\n${LINES.join("\n")}\n-->\n`,
  ".py": hashes,
  ".ps1": hashes,
};
const SKIP = new Set(["node_modules", "target", "gen", "dist", ".git", ".fixtures", ".internal", "refi"]);

const root = resolve(import.meta.dirname, "..");
const fix = process.argv.includes("--fix");
const missing = [];
let count = 0;
(function walk(dir) {
  for (const f of readdirSync(join(root, dir), { withFileTypes: true })) {
    const path = dir ? `${dir}/${f.name}` : f.name;
    if (f.isDirectory()) {
      if (!SKIP.has(f.name)) walk(path);
      continue;
    }
    const head = STYLES[extname(f.name)];
    if (!head) continue;
    count++;
    const text = readFileSync(join(root, path), "utf8").replaceAll("\r\n", "\n");
    // A shebang or a doctype has to stay the first line.
    const first = /^(#!.*|<!doctype.*)\n/i.exec(text)?.[0] ?? "";
    if (text.startsWith(first + head)) continue;
    if (fix) writeFileSync(join(root, path), first + head + text.slice(first.length));
    else missing.push(path);
  }
})("");
if (missing.length) {
  console.error(`These files lack the licence header. Run "pnpm headers --fix".\n${missing.join("\n")}`);
  process.exit(1);
}
console.log(`${count} files carry the licence header`);
