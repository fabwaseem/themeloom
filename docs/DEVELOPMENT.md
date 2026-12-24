# Development

## What you need

- Node 24 and pnpm 12
- Rust 1.94.1 or newer
- The [system packages for Tauri](https://v2.tauri.app/start/prerequisites/). On Windows: the MSVC build tools and WebView2.

## Run

```sh
pnpm install
pnpm tauri dev
```

The first run downloads PDFium for your system into `src-tauri/resources/pdfium`. `tools/pdfium.mjs` holds the fixed address and the hash. If you call `cargo` directly on a fresh copy, run `pnpm pdfium` first.

The window's page uses port 1441. Set `THEMELOOM_DATA_DIR` to a folder of its own, so that you never test on real projects.

## Check

| Command | What it does |
|---|---|
| `pnpm headers` | Every source file names its licence and copyright. `--fix` adds the lines |
| `pnpm lint`, `pnpm typecheck`, `pnpm test` | Biome, TypeScript, Vitest |
| `cargo clippy --all-targets -- -D warnings` in `src-tauri` | Rust lint |
| `cargo test` in `src-tauri` | Rust tests |
| `pnpm e2e` | Drives the real window. Windows only, see below |
| `pwsh tools/validate-refi.ps1 file.qdpx` | Checks an export against the official REFI-QDA schema |
| `pnpm notices` | Rebuilds the list of licences and stops at one that does not fit AGPL-3.0 |

Two Rust tests also read ten published research projects from `.fixtures/qdpx`. They are not in the repository and the tests skip them when they are missing.

### Tests with the real window

```sh
python tools/test-files.py
cd src-tauri
cargo build
cd ..
pnpm e2e
```

`tools/test-files.py` makes the invented files to import and needs `python-docx`, `reportlab`, `pillow` and ffmpeg. The tests connect to the debug build through the debugging port of WebView2 (9341) and use an empty data folder in `.fixtures`. They leave the mouse, the clipboard and your own projects alone. One suite: `node e2e/run.mjs findings`. Pictures of every screen: `node e2e/sizes.mjs --shots`.

## Build an installer

```sh
pnpm tauri build
```

The result is in `src-tauri/target/release/bundle`. It is not signed. On macOS it has an ad-hoc signature, which Apple chips need to start an app at all.

## Sample study

The study, its people and all quotes are invented. The texts are in `src-tauri/resources/sample`, with small marks that name the codes. `tools/sample-files.py` draws the floor plan and the handbook. `tools/sample-audio.py` made the recording with Kokoro 82M, an openly licensed speech model.

## Notes

- `src/lib/ipc.ts` is written by hand. Keep it in step with `commands.rs`.
- Updates are switched off by two empty constants in `src-tauri/src/update.rs`.
- [PERFORMANCE.md](PERFORMANCE.md) has measured times. [DESIGN.md](../DESIGN.md) has the rules for the look.
