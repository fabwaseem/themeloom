// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Keeps a test copy of the app open until its window is closed: node e2e/keep.mjs [folder] [keep]
import { launch, serve, stopServing } from "./app.mjs";

await serve();
const app = await launch({ folder: process.argv[2] ?? "keep", fresh: process.argv[3] !== "keep" });
console.log("open", app.child.pid, app.openedIn);
await new Promise((r) => app.child.once("exit", r));
stopServing();
process.exit(0);
