// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Collects the licences of everything that is shipped into src-tauri/resources/NOTICES.txt.
// Usage: node tools/notices.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const texts = new Map();
const parts = [];
const texted = (dir) =>
  existsSync(dir)
    ? readdirSync(dir)
        .filter((f) => /^(licen[cs]e|copying|notice|unlicense|ofl)/i.test(f) && !/\.(rs|js|json)$/i.test(f))
        .flatMap((f) => {
          try {
            return [readFileSync(resolve(dir, f), "utf8").replace(/\r/g, "").trim()];
          } catch {
            return [];
          }
        })
    : [];
/** Licences whose code may be combined with and shipped under AGPL-3.0. */
const FITS =
  /^(MIT(-0)?|Apache-2\.0( WITH LLVM-exception)?|BSD-[123]-Clause|ISC|Zlib|0BSD|CC0-1\.0|Unlicense|MPL-2\.0|OFL-1\.1|Unicode-3\.0|BSL-1\.0|CDLA-Permissive-2\.0|bzip2-1\.0\.6|LGPL-2\.1-or-later)$/;
const conflicts = [];
const fits = (licence) =>
  licence
    .replace(/[()]/g, "")
    .split(/ OR |\//)
    .some((way) => way.split(/ AND | and /).every((l) => FITS.test(l.trim())));
const add = (name, version, licence, dir) => {
  if (!fits(licence)) conflicts.push(`${name} ${version}: ${licence}`);
  parts.push(`${name} ${version}  ${licence}`);
  for (const t of texted(dir)) texts.set(t, [...(texts.get(t) ?? []), `${name} ${version}`]);
};

const cargo = (...a) =>
  execFileSync("cargo", a, { cwd: resolve(root, "src-tauri"), encoding: "utf8", maxBuffer: 2 ** 28 });
const meta = JSON.parse(cargo("metadata", "--format-version", "1", "--locked"));
// One list for every system the app is built for.
const TARGETS = [
  "x86_64-pc-windows-msvc",
  "x86_64-unknown-linux-gnu",
  "aarch64-apple-darwin",
  "x86_64-apple-darwin",
];
const used = new Set(
  TARGETS.flatMap((t) =>
    cargo("tree", "--locked", "-e", "normal", "--target", t, "--prefix", "none", "--format", "{p}")
      .split("\n")
      .map((l) => l.split(" ").slice(0, 2).join(" ").trim()),
  ),
);
for (const p of meta.packages.sort((a, b) => a.name.localeCompare(b.name)))
  if (p.source && used.has(`${p.name} v${p.version}`))
    add(p.name, p.version, p.license ?? "see its text", dirname(p.manifest_path));

const seen = new Set();
const node = (name, from) => {
  let dir;
  for (let d = from; !dir; d = dirname(d)) {
    if (existsSync(resolve(d, "node_modules", name, "package.json"))) dir = resolve(d, "node_modules", name);
    if (d === dirname(d)) return;
  }
  const p = JSON.parse(readFileSync(resolve(dir, "package.json"), "utf8"));
  if (seen.has(`${name}@${p.version}`)) return;
  seen.add(`${name}@${p.version}`);
  add(name, p.version, p.license ?? "see its text", dir);
  for (const d of Object.keys(p.dependencies ?? {})) node(d, realpath(dir));
};
const { realpathSync: realpath } = await import("node:fs");
for (const d of Object.keys(JSON.parse(readFileSync(resolve(root, "package.json"), "utf8")).dependencies))
  node(d, root);
add("PDFium", "chromium/8179", "BSD-3-Clause and Apache-2.0", resolve(root, "src-tauri/resources/pdfium"));

const line = "-".repeat(78);
writeFileSync(
  resolve(root, "src-tauri/resources/NOTICES.txt"),
  [
    "Themeloom is made with the open-source parts below. Thank you to everyone who wrote them.",
    parts.join("\n"),
    ...[...texts].map(([t, who]) => `${line}\n${who.join(", ")}\n${line}\n\n${t}`),
  ].join("\n\n"),
);
console.log(`${parts.length} parts, ${texts.size} licence texts`);
if (conflicts.length) {
  console.error(`Check these licences against AGPL-3.0 by hand:\n${conflicts.join("\n")}`);
  process.exit(1);
}
