# Performance

Measured on 24 December 2026 with the **release** build of the last version before 0.1.0, on a desktop PC with Windows 11 while other programs were being built on it. A slower laptop will take longer; none was tested.

## Start and memory (`node tools/measure.mjs`)

| What | Budget | Measured |
|---|---|---|
| Start to first content, empty data folder, first run | 2000 ms | 757 ms |
| Start to first content with the sample study, five runs | 1500 ms | 379 to 555 ms |
| Private memory after ten quiet seconds, all 7 processes | 450 MB | 390 to 415 MB |
| Installer | 20 MB | 12.45 MiB |

Most of the memory belongs to WebView2, the browser engine of Windows.

## A large study (`e2e/large.mjs`)

60 interviews, 600,000 words, 180 codes, 9,000 codings. Import and export were timed on the debug build only, because only that one lets a test choose files.

| Step | Budget | Release | Debug |
|---|---|---|---|
| Import `.qdpx` | 30,000 ms | – | 1301 ms |
| Open another interview | 1000 ms | 300 ms | 326 ms |
| Code a passage | 700 ms | 75 ms | 113 ms |
| Undo it | 700 ms | 60 ms | 198 ms |
| Show all 9,000 quotes | 2500 ms | 815 ms | 839 ms |
| Scroll far down the quotes | 1500 ms | 33 ms | 87 ms |
| Codes together, 180 by 180 | 4000 ms | 999 ms | 2113 ms |
| Word counts | 5000 ms | 198 ms | 810 ms |
| Themes map | 2500 ms | 11 ms | 15 ms |
| Export `.qdpx` | 30,000 ms | – | 2719 ms |

Times include the test tool's own steps, so the app is a little faster than the table. Run the debug build first, then `THEMELOOM_E2E=release`.
