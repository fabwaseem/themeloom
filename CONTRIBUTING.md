# Contributing

Thank you for helping. Small, focused changes are the easiest to review.

## Before you start

- **Bugs:** search the [issues](https://github.com/fabwaseem/themeloom/issues), then open one with the steps that cause the problem.
- **Larger changes:** open an issue first, so that nobody writes code that does not fit.
- **Security problems:** follow [SECURITY.md](SECURITY.md) instead of opening an issue.

**Never share real research data.** Do not attach interviews, projects or screenshots with real participants. Rebuild the problem with the sample study or invented text.

## Making a change

1. Set up the project as described in [DEVELOPMENT.md](docs/DEVELOPMENT.md).
2. Make the change, with a test that fails without it where that is possible.
3. Run the checks:

   ```sh
   pnpm headers
   pnpm lint
   pnpm typecheck
   pnpm test
   cd src-tauri
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. If the window changed, run `pnpm e2e` on Windows, or say in the pull request that you could not.
5. Add a line to `CHANGELOG.md` under Unreleased.

## Rules that matter here

- A coded passage never moves off its words. Changes to anchors, import or undo need tests.
- Projects from earlier versions must open.
- No telemetry and no new network address without a discussion first.
- New dependencies need a licence that fits AGPL-3.0. Run `node tools/notices.mjs` after adding one.
- Sample and test content is invented or openly licensed, with its source noted.
- [DESIGN.md](DESIGN.md) describes the look: only codes carry colour.

## Licence of contributions

By contributing you agree that your work is published under [AGPL-3.0-only](LICENSE). New source files start with the two header lines used in the others; `pnpm headers --fix` adds them.

Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md).
