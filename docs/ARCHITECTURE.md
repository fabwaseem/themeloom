# Architecture

Themeloom is a [Tauri](https://tauri.app) app: a Rust program that owns the data, and a React window that shows it.

```
src/                    the window (React, TypeScript, Tailwind)
  features/             one folder for each view: read, codes, quotes, analysis, themes, findings, …
  lib/ipc.ts            every command the window can call, with its types
  lib/anchor.ts         converts between text positions of JavaScript and of the project
  lib/platform.ts       what differs between Windows, macOS and Linux
src-tauri/src/
  commands.rs           the commands, checked and passed on
  service/              open projects, imports, library, reports, settings, keys, suggestions
  core/                 pure logic: readers, REFI-QDA, agreement, analysis, manuscript check
  db/                   schema, queries, operations and undo
  protocol.rs           loom:// serves recordings, pictures and PDF pages to the window
  platform/             code for one operating system
e2e/                    tests that drive the real window on Windows
tools/                  scripts for headers, notices, PDFium and sample files
```

## Decisions that shape the code

**Rust does all reading, writing and counting.** The window has no permission for files, shell or network. It names things by id, and Rust looks them up. A path is accepted only after the user chose it in a dialog or dropped it on the window.

**Positions are Unicode code points from 0, with `\n` as the line end.** That is what REFI-QDA uses. JavaScript counts UTF-16 units, so `lib/anchor.ts` is the one place that converts.

**Undo is written by the database.** Each change runs in one transaction. Triggers record the inverse SQL of every row they see change, so undo is exact for every feature, and an interrupted change leaves nothing half done.

**Editing a text moves its codes.** An edit is reduced to the characters that were really replaced. Passages around it move or shrink, and one whose words are all gone is removed. A property test makes random edits and checks every surviving character.

**A project is a folder** with `project.db` (SQLite) and the files of its sources under names made by the app. It is copied when it is first opened each day.

**Exchange follows the standard, and forgives.** `core/refi.rs` reads the habits of other programs and writes files that pass the official schema. What REFI-QDA cannot express, such as findings, is kept in an extra part of the package and also written as memos.

**Files from others are not trusted.** XML has limits for size and depth and no document type definitions. Names inside a package are never used as paths.

## Suggestions

`service/assist.rs` sends the text and the code definitions to the service the user chose, and expects quotes with code names back. Each quote must be found in the text word for word. Nothing is applied until the user accepts it.

## Differences between systems

| | Windows | macOS | Linux |
|---|---|---|---|
| Web engine | WebView2 | WKWebView | WebKitGTK |
| Title bar | Drawn by the app, with a system window over the maximise button for snap layouts | Drawn by the app under the system's three buttons | Drawn by the app |
| Command key | Ctrl | Cmd | Ctrl |
| Recordings | `loom` protocol with ranges | `loom` protocol with ranges | Fetched, then played from memory, because WebKitGTK cannot play from an app's own protocol |
| Printing | `window.print` | Tauri's print command | `window.print` |
| PDFium | `pdfium.dll` | `libpdfium.dylib` | `libpdfium.so` |

Settings for one system are in `src-tauri/tauri.windows.conf.json`, `tauri.macos.conf.json` and `tauri.linux.conf.json`.
