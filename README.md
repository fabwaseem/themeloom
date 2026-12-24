<p align="center"><img src="assets/logo.png" width="112" alt="Themeloom logo: three coloured threads woven under and over three pale ones"></p>

<h1 align="center">Themeloom</h1>

<p align="center">A free desktop app for coding interviews, building themes and checking that every finding rests on what people said.</p>

<p align="center">
  <a href="https://github.com/fabwaseem/themeloom/actions/workflows/ci.yml"><img src="https://github.com/fabwaseem/themeloom/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/fabwaseem/themeloom/releases"><img src="https://img.shields.io/github/v/release/fabwaseem/themeloom?include_prereleases" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/fabwaseem/themeloom" alt="Licence: AGPL-3.0"></a>
</p>

![An interview in Themeloom with coded passages and a woven stripe for each code in the margin](docs/screenshots/read.png)

## Why it exists

Qualitative researchers read interviews closely, mark passages with codes, and gather the codes into themes. Later a supervisor or reviewer asks where a theme comes from. The answer is often spread over a coding program, a spreadsheet and memory.

Themeloom keeps that trail. Each finding lists the quotes for and against it, who coded them, when, and under which earlier code name. Before you hand in a chapter, it compares every quotation in it with the transcripts, word by word.

Everything works offline and stays on your computer.

## What it does

**Read and code.** Import Word, PDF, RTF, plain text and subtitle files, pictures, sound and film. Select words and type to code them. Codes stay on their words when you correct the text, and every step can be undone.

**Weigh the evidence.** Sort the quotes under a finding into those that support it, those that speak against it, and those set aside. Themeloom shows which participants are silent.

![A finding with its supporting and opposing quotes on two piles](docs/screenshots/findings.png)

**Check a manuscript.** Open a chapter as Word, PDF, LaTeX or text. Each quotation is reported as exact, changed, not found, or given to the wrong person.

![A manuscript with a changed quotation marked](docs/screenshots/manuscript.png)

**Ask questions of the codes.** Combine codes with and, or, not and near. Compare codes by case, see which codes meet, count words, and see how many new codes each source added.

![A table of codes by participant](docs/screenshots/codes-by-case.png)

**Work with a colleague.** Take in a colleague's copy of the project and compare the coding, with percent agreement and Cohen's kappa and [the calculation behind them](docs/AGREEMENT.md).

**Move your work.** Projects and codebooks go in and out in the open [REFI-QDA](https://www.qdasoftware.org) format (`.qdpx`, `.qdc`), which NVivo, ATLAS.ti, MAXQDA and others also use. Tables and reports are saved as Word, Excel or CSV.

![The themes map, with codes gathered into themes](docs/screenshots/themes.png)

## Download

Get the newest version from [Releases](https://github.com/fabwaseem/themeloom/releases). If there is no release yet, [build it from source](#build-from-source).

| System | File |
|---|---|
| Windows 10 or 11, 64 bit | `Themeloom_…_x64-setup.exe` |
| macOS 13 or later, Apple silicon | `Themeloom_…_aarch64.dmg` |
| Linux, 64 bit | `Themeloom_…_amd64.AppImage`, `.deb` or `.rpm` |

The files are **not signed**, so Windows and macOS show a warning. [INSTALL.md](docs/INSTALL.md) explains what you will see and how to check a file before you open it.

## First steps

1. Open Themeloom and choose the sample study. It is an invented study of a repair café, with interviews, field notes, a recording and finished findings.
2. In **Read**, select a few words and start typing. Pick a code or make a new one.
3. Open **Findings**, choose a finding, and follow a quote back to its place in the interview.
4. Make your own project and add your files with `Ctrl+O` (`⌘O` on a Mac), or drop them on the window.

The [user guide](docs/USER_GUIDE.md) covers the rest.

## Platform support

This is a first version that nobody outside the project has tried. Keep your original files.

| | Windows | macOS | Linux |
|---|---|---|---|
| State | Used and tested on Windows 11 | Built and started by machine, not tried by a person | Built and started by machine, not tried by a person |
| Reading, coding, findings, analysis, exchange, reports | Yes | Yes | Yes |
| Sound and film | Yes, with the codecs of Windows | Yes, with the codecs of macOS | Yes, with GStreamer. The file is read into memory first, so long films need much memory |
| API key storage | Credential Manager | Keychain | Secret Service, such as GNOME Keyring or KWallet |
| Window | Own title bar with snap layouts | Own title bar with the system's buttons | Own title bar |
| Page reloads after a crash of the web engine | Yes | Yes | No. Restart the app; saved work is not affected |

## Privacy

Themeloom has no account, no telemetry and no update check. It uses the network only if you turn on code suggestions and ask for one. You choose between a model on your own computer, Anthropic, or another service. The app says what is sent and asks for consent first. Details are in [PRIVACY.md](docs/PRIVACY.md).

Projects are **not encrypted** by the app. Use the disk encryption of your system.

## Build from source

You need Node 24, pnpm 12, Rust 1.94.1 or newer, and the [system packages for Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/fabwaseem/themeloom
cd themeloom
pnpm install
pnpm tauri build
```

The build downloads one binary, PDFium, from a fixed address and checks its hash. See [DEVELOPMENT.md](docs/DEVELOPMENT.md) for tests and [ARCHITECTURE.md](docs/ARCHITECTURE.md) for how the parts fit together.

## Contributing

Bug reports, corrections to the documentation and code are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md). Reports from macOS and Linux help most. Please never attach real interviews to an issue.

Questions: [SUPPORT.md](SUPPORT.md). Security problems: [SECURITY.md](SECURITY.md). Plans: [ROADMAP.md](ROADMAP.md).

## Licence

Copyright © 2026 [Waseem Anjum](https://fabwaseem.com/).

Themeloom is free software under the [GNU Affero General Public License, version 3 only](LICENSE), without any warranty. Parts made by others keep their own licences, listed in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
