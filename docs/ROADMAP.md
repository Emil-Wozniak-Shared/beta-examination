# Roadmap: plan for further steps

> **Status (2026-12-13):** phases 0–6 are implemented (see TODO.md for what was done
> differently and what remains: CI on GitHub, signed installers).

Each phase ends with something runnable and tested. Detailed tasks are in TODO.md.

## Phase 0: Foundation (½ day)
* `git init`, Cargo workspace (`beta-core`, `beta-io`, `beta-app`), `rustfmt`/`clippy` config, licence file.
* CI matrix (Linux, Windows, macOS) running fmt, clippy and test.
* Copy fixtures from `docs/results` to `tests/fixtures`.
* **Exit:** an empty Slint window builds and runs on all three operating systems in CI.

## Phase 1: Core calculation engine (2–3 days)
* `diag` (Issue / Computed), `stats`, `curve`, `calc`, following SPREADSHEET_SPEC.md.
* The A16_244 golden test passes, with corrected values for defects D1–D8.
* Never-panic property tests.
* **Exit:** `cargo test -p beta-core` is green, and every number in the sheet is reproduced.

## Phase 2: I/O (1–2 days)
* MicroBeta parser: header-driven columns, skips AVERAGE/STDDEV rows, detects normalization files.
* Layout templates (TOML) with a default "Kortyzol 24×16".
* Project save/load (`.beta.json`, versioned).
* A small `beta-cli` (`beta-cli A16_244.txt --layout kortyzol`) that prints the results.
  This lets the scientists check the numbers before the GUI exists.
* **Exit:** every file in `docs/results` parses, and the CLI output matches the spreadsheet.

## Phase 3: Slint GUI MVP (3–5 days)
* Import, then Tubes (role, exclude), Curve (tables and chart), Samples (labels, dilution).
* Live recalculation, red/amber highlighting, issue tooltips.
* **Exit:** a scientist can repeat the A16_244 workflow end to end without Excel.

## Phase 4: Reporting and export (2 days)
* A report view equivalent to `Wydruk`.
* XLSX export (values and highlights), CSV, and PDF.

## Phase 5: QC and polish (2 days)
* Configurable QC thresholds (settings dialog), outlier suggestions, extrapolation flags.
* Polish/English translations, keyboard navigation, remembering the last directory.

## Phase 6: Distribution (1–2 days)
* Packaging with `cargo-dist`/`cargo-packager`: AppImage/.deb, MSI, .dmg (universal).
* User guide (PL/EN), with screenshots, in `docs/USER_GUIDE.md`.
* **Exit:** release v1.0, with installers attached to a tagged release.

## Later (backlog)
* Done since: 4-PL / weighted fits, curve reuse for samples-only runs, assay history and trend QC (Levey–Jennings, Westgard rules), batch import into the QC history.

## Immediate next step
Answer OPEN_QUESTIONS.md items 1, 2, 4 and 10 (they affect the defaults and the licence),
then start Phase 0 and Phase 1.
