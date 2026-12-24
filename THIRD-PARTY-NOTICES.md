# Third-party notices

Themeloom contains work by many other people. The complete list, with every licence text, is in [`src-tauri/resources/NOTICES.txt`](src-tauri/resources/NOTICES.txt). It is installed with the app and opens from Settings, About, Third-party notices.

| Part | Licence |
|---|---|
| Rust and npm packages | Mostly MIT, Apache-2.0, BSD and ISC. A few are MPL-2.0 (Symphonia, cssparser, selectors and others) and are used unchanged |
| PDFium, build chromium/8179 from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries) | BSD-3-Clause and Apache-2.0, [full text](src-tauri/resources/pdfium/LICENSE.txt) |
| Fonts Figtree and Newsreader | SIL Open Font License 1.1 |
| Phosphor icons | MIT |

Used by the project but not part of the app:

| Part | Licence |
|---|---|
| REFI-QDA schemas in `tools/refi`, Copyright 2019 REFI-QDA, [qdasoftware.org](https://www.qdasoftware.org) | MIT, [text](tools/refi/LICENSE) |
| Kokoro 82M, the speech model that read the invented sample interview aloud | Apache-2.0. Only the finished recording is included |

`node tools/notices.mjs` rebuilds the list for Windows, macOS and Linux and stops if a licence does not fit AGPL-3.0.
