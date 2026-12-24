// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Fetches the PDFium library for a platform into src-tauri/resources/pdfium, once.
// The address and the hash are pinned, so another file is refused.
// Usage: node tools/pdfium.mjs [win-x64 | linux-x64 | mac-arm64 | mac-x64]
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const RELEASE = "https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179";
const FILES = {
  "win-x64": ["bin/pdfium.dll", "836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6"],
  "linux-x64": ["lib/libpdfium.so", "b4766a6bf2856efbcc6c3cc7d6ae9022bdc6bb36ddc1acdd92d1f1873f773f4b"],
  "mac-arm64": ["lib/libpdfium.dylib", "44b7c6f55dd33454d0909728bd0adf6c86a8e141b36f07a6b6f50e228e1dfb46"],
  "mac-x64": ["lib/libpdfium.dylib", "b29bbfe37efcad5b443fa3556c0485ec96fc1992d5b19d84df49d48fbed1d0d2"],
};

const system = { win32: "win", linux: "linux", darwin: "mac" }[process.platform];
// Tauri sets this for its build commands, so an Intel build on an Apple silicon Mac is right too.
const arch = { x86_64: "x64", aarch64: "arm64" }[process.env.TAURI_ENV_ARCH] ?? process.arch;
const wanted = process.argv[2] ?? `${system}-${arch}`;
if (!FILES[wanted]) {
  console.error(`There is no pinned PDFium for ${wanted}. Choose one of: ${Object.keys(FILES).join(", ")}`);
  process.exit(1);
}
const [inside, hash] = FILES[wanted];
const dir = resolve(import.meta.dirname, "../src-tauri/resources/pdfium");
const file = join(dir, inside.split("/")[1]);
const mark = `${file}.sha256`;
if (existsSync(file) && existsSync(mark) && readFileSync(mark, "utf8") === hash) process.exit(0);

const answer = await fetch(`${RELEASE}/pdfium-${wanted}.tgz`);
if (!answer.ok) throw new Error(`PDFium could not be downloaded: ${answer.status}`);
const packed = Buffer.from(await answer.arrayBuffer());
const got = createHash("sha256").update(packed).digest("hex");
if (got !== hash) throw new Error(`The downloaded PDFium is not the pinned one: ${got}`);

const temp = mkdtempSync(join(tmpdir(), "pdfium-"));
try {
  writeFileSync(join(temp, "pdfium.tgz"), packed);
  // A bare file name, because GNU tar reads "C:" as another computer.
  execFileSync("tar", ["-xzf", "pdfium.tgz"], { cwd: temp });
  mkdirSync(dir, { recursive: true });
  copyFileSync(join(temp, inside), file);
  writeFileSync(mark, hash);
} finally {
  rmSync(temp, { recursive: true, force: true });
}
console.log(`PDFium for ${wanted} is ready.`);
