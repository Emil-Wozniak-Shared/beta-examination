# CLAUDE.md

Rust + Slint desktop app that replaces the RIA workbook `docs/A16_244.xlsx`. See README.md.

- The source of truth for the math is `docs/SPREADSHEET_SPEC.md`. When a formula changes, update the spec and the golden test together.
- `beta-core` must stay pure: no I/O, no UI, and no panics on any input. Errors become `Computed { value: None, issues }`; they are never `unwrap`ped.
- Statistics follow Excel semantics: STDEV is the sample SD (n−1), and LOG is base 10.
- Track progress in `docs/TODO.md`. Ask the user about anything listed in `docs/OPEN_QUESTIONS.md` rather than guessing.
- Fixtures are real counter files in `docs/results/`. Never modify them.
- Verify UI changes headlessly: `BETA_SCREENSHOT_DIR=/tmp/shots cargo run -p beta-app -- tests/fixtures/A16_244.txt` writes `tab-N.ppm` and `edited-tab-N.ppm`. Convert them with `magick x.ppm x.png`. Set `BETA_SCREENSHOT_SIZE=1500x1300` for a larger window. Set `BETA_SCREENSHOT_HISTORY=docs/results` to fill the QC history tab (`history-tab-5.ppm`; without a file argument, `history-only.ppm`). `BETA_SCREENSHOT_SCALE=2` renders at HiDPI; `BETA_SCREENSHOT_POINTER=x,y` (logical px) hovers there on the Curve tab (`hover-tab-2.ppm`). `chart-click-tab-2.ppm` shows a chart click (tube 10 excluded).
- New user-facing texts need an entry in `lang/beta-app.pot` and a Polish entry in `lang/pl/LC_MESSAGES/beta-app.po`. This covers `@tr("…")` in `.slint` files, and English strings passed to `Lang::tr`, `text::t` or the app's `tr()` in Rust. `crates/beta-io/tests/i18n.rs` fails on gaps.
- Floats formatted inside Slint follow the UI locale (Polish uses a decimal comma). Never build machine-readable strings (e.g. path commands) from floats in Slint; round them or build the string in Rust.
- Before committing, run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
