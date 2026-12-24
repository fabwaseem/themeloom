# Security

## Reporting a problem

Please report privately through GitHub: open the [Security tab](https://github.com/fabwaseem/themeloom/security) and choose **Report a vulnerability**. Do not open a public issue, and do not include real research data.

Say what an attacker could do, which version you used, and how to repeat it. One person maintains the project, so there is no guaranteed time for an answer. Only the newest version gets fixes.

## What is protected, and what is not

Themeloom has not been audited by anyone outside the project.

| Data | Where | Protection |
|---|---|---|
| Interviews, codes, memos, findings | One folder for each project in the app's [data folder](docs/PRIVACY.md#where-your-data-is) | The file permissions of your account. **Not encrypted.** Use BitLocker, FileVault or LUKS |
| The last twelve copies of each project | In the project's folder | The same |
| Your own API key | Credential Manager, Keychain or Secret Service | Never written to a file or log, never sent back to the window |

## Threats considered

| Threat | What stands in the way | Tested by |
|---|---|---|
| A project file from a stranger tries to write outside the project | Files are stored under names the app makes itself. Paths in the project are only looked up inside the package, never on the computer | `hostile_packages_do_no_harm` |
| A project file tries to read files of the computer or to blow up in memory (XML entities) | Document type definitions are refused. XML is limited to 1 GB, each media file to 16 GB | the same test |
| A file with thousands of levels ends the app | Found by the test above: it did. Files deeper than 200 levels are now refused before the parser starts | the same test, `counts_levels_and_nothing_else` |
| Damaged Word and RTF files | Refused, or read as far as they go, with a sentence that says so | `damaged_files_are_refused`, `broken_input_does_not_fail` |
| Text that looks like code (`<script>`) in names, quotes or memos | Shown as text. The evidence pack escapes everything and has a policy that forbids every script | `hostile_text_stays_text` |
| A quote that starts with `=` becomes a formula in Excel | Disarmed in CSV files, stored as text in workbooks | `csv_quotes_and_disarms_formulas` |
| The page is taken over | A strict content policy: only the app's own scripts. The page has no permission for files, shell or network. A path is accepted only after you chose it in a file dialog or dropped it on the window | `capabilities/main.json`, `App::choose` |
| Participant data leaves the computer | No telemetry. Suggestions are off, need consent for each service, and say what is sent. Other services must use https | `addresses_must_be_safe`, `e2e/suggest.mjs` |
| A model invents quotes | Each suggested quote must be found word for word in the text, or it is dropped | `only_exact_quotes_of_known_codes_pass` |
| Names left in shared files | "Replace names" works on whole words in text, and the evidence pack can hide names. **It cannot find indirect clues**, such as a job in a small town. The app says so | `names_are_hidden_as_whole_words`, `pseudonyms_keep_coding_on_the_same_words` |
| Another program under the same user account | **Not protected** | – |

PDF files are opened with PDFium, the engine of Chrome, inside the app's own process and not in a sandbox. A PDF that attacks PDFium itself could reach your account. Keep Themeloom up to date.

## No lost work

- Each change is one database step. Ending the app in the middle of the work loses nothing (`e2e/recover.mjs`).
- On Windows and macOS, if the browser engine behind the window crashes, the window loads again and shows the same project (`e2e/recover.mjs`). This did happen during testing on Windows inside Microsoft's `msedge.dll`.
- A project is copied when it is first opened each day and before an older copy is brought back.

## Dependencies, checked on 24 December 2026

- `pnpm audit --prod`: no known vulnerabilities.
- Rust packages against the RustSec list: no known vulnerabilities. Four are no longer maintained: `chrono`, `zbus_names`, `zvariant` and `zvariant_derive`. The last three are part of Linux support.
