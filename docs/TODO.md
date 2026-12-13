# TODO

Legend: `[ ]` open · `[x]` done · `[~]` done differently, see note · (Dn) = fixes spreadsheet defect n from SPREADSHEET_SPEC.md §8

## Phase 0: Foundation
- [x] Read the source files and reverse-engineer the spreadsheet (SPREADSHEET_SPEC.md)
- [x] Document the counter file format (MICROBETA_FORMAT.md)
- [x] Architecture, roadmap, open questions
- [x] Answers to OPEN_QUESTIONS.md implemented (see its last section). #9 is still open, see Next.
- [x] `git init`, `.gitignore`
- [x] LICENSE: MIT OR Apache-2.0 (#10). Slint is used under Royalty-free 2.0 with the `AboutSlint` attribution in Settings. See NOTICE.md.
- [x] Cargo workspace: `crates/beta-core`, `crates/beta-io`, `crates/beta-cli`, `crates/beta-app`
- [x] Slint app (`slint-build` in `build.rs`, bundled PL translation)
- [x] GitHub Actions: fmt, clippy `-D warnings`, test on ubuntu/windows/macos, plus a headless screenshot artifact (`.github/workflows/ci.yml`). Not yet run on GitHub.
- [x] `tests/fixtures/`: A16_244.txt, A11_000.txt, N16.txt, A16_349.txt, MBETA.P01

## Phase 1: beta-core
- [x] `diag.rs`: `Severity`, `IssueCode`, `Issue`, `Computed<T>` (map / and_then merge issues), PL/EN titles
- [x] `stats.rs`: mean, sample SD (n−1), CV%, Diff%, safe division
- [x] `model.rs`: `Role`, `Tube`, `SampleGroup`, `Assay`, `Settings`, `regroup_samples`
- [x] Group stats for T, NSB, B0 and each standard: mean, N, CV, Diff% per replicate (D1, D2)
- [x] Summary block: %B0, %T, B0/T, NSB/T (D4)
- [x] `curve.rs`: %B, logit, OLS fit on a single point set (D3)
- [x] Drop invalid standards with `StandardDropped` (D6). `NoCurve` when n < 3, net ≤ 0, or NSB/B0 missing
- [x] Inverse prediction with `AboveB0` / `BelowNsb` (D5)
- [x] Back-fit table, level CV, mean/SD, readout error
- [x] ED80/ED50/ED20
- [x] Samples: readout × per-group dilution (D15), partial-group fallback (D5), `Extrapolated` and `HighCv` (D13), `< LoD` / `> max` markers
- [x] Data-driven sample count (D7) and pair index (D8)
- [x] `qc.rs` with 7 checks (D14). Blank-vs-NSB check
- [x] Golden test against A16_244 (`crates/beta-core/tests/golden_a16_244.rs`, 14 tests: also Dixon, units, range markers, reference curve)
- [x] proptest: no panics, readout round-trip, fit robustness

## Phase 2: beta-io
- [x] MicroBeta parser: metadata, columns by header name, CRLF/LF, skips AVERAGE/STDDEV rows, PLATES cross-check
- [x] Detect normalization-only files and return a friendly error
- [x] Layout templates (TOML) with a built-in "Kortyzol 24×16" and "Samples only". User templates are read from the config dir.
- [x] Project file `.beta.json` (schema version, embedded raw file, atomic save)
- [x] `beta-cli` binary
- [x] Parse every file in `docs/results` in a test (found that A16_349.txt was hand-edited: PLATES ≠ COLUMNS)

## Phase 3: beta-app (Slint)
- [x] App shell: tabs, file dialogs (`rfd`), last directory remembered, unsaved-changes prompt, keyboard shortcuts
- [x] Run view: metadata, layout picker, plate grid coloured by role and status
- [x] Tubes view: editable role/dose/exclude/reason, live recalculation
- [x] Curve view: regression, ED values, back-fit, QC, summary block, points table, run issues
- [x] Charts: both charts of the workbook (SPREADSHEET_SPEC §4.3a), drawn natively with Slint `Path` and elements instead of plotters (no extra dependency, crisp at any DPI; checked at scale 2 with `BETA_SCREENSHOT_SCALE=2`). Calibration curve with Excel-style equation and R² (4-PL: A–D); "Błąd odczytu KK" deviation chart (Delta % per standard tube, 0 % line). Drawn legend markers, hover readout (tube, dose, %B, logit / Δ), click a point to exclude/include its tube. Same geometry in the HTML and PDF reports. Also fixed: a table title in the PDF could be left alone at the bottom of a page; QC failure messages named the QC item in English in Polish reports.
- [x] Samples view: label, description, remarks, dilution, bulk dilution, results, issue text
- [x] Highlight styles: Error red, Warning amber, Excluded grey
- [x] Headless screenshot mode (`BETA_SCREENSHOT_DIR`), used for verification and CI

## Phase 4: Report and export
- [x] Report view (the `Wydruk` equivalent; D9, D10)
- [x] XLSX export (`rust_xlsxwriter`) with highlighted cells
- [x] CSV export
- [x] PDF: a self-contained printable HTML report (print to PDF from the browser), and a native PDF export (see below).

## Phase 5: QC and polish
- [x] Settings tab: thresholds, partial-group policy, save as default
- [x] Units (#7): a standards unit and a result unit per assay, ng/ml by default, mass↔molar via molar mass (`beta-core/src/units.rs`). The standard series is set per template (D11).
- [x] Outlier suggestions with a selectable rule: off / Diff % / Dixon Q95 (#3), "Exclude suggested" button, manual exclusion with a reason (D12)
- [x] Out-of-range markers with the number, e.g. `< 1.25 (0.422)` (#5)
- [x] Tubes 23–24 are `Unused` in the Kortyzol template (#1)
- [x] Empty cassette positions (#2): role `Empty` (∅), detected at the end of the run by cpm (`Assay::mark_empty_tail`, setting `empty_max_cpm`); `PossiblyEmpty` warning for low tubes inside a run
- [x] Cassette overview drawn as the physical grids (4×6, 8×12 or 16×24), wrapped to the window width
- [x] Curve reuse from another run or an unchanged project (#12, `beta-io/src/reference.rs`)
- [x] i18n PL/EN: Slint `@tr` + bundled `lang/pl/…/beta-app.po`, and core/report texts via `Lang`
- [x] Add languages by dropping in a `.po` file, detected at build time (#11, docs/TRANSLATING.md)

## Phase 6: Distribution
- [x] Packaging config (`cargo-packager` metadata in `crates/beta-app/Cargo.toml`) and a release workflow on `v*` tags. No installer has been produced on all three operating systems yet.
- [x] USER_GUIDE.md (PL/EN)
- [x] About section with version and Slint attribution (`AboutSlint`)

## Next
- [x] Read the MicroBeta2 instrument manual (https://biotech.ug.edu.pl/sites/default/files/_nodes/strona-biotechnologia/62586/files/instrukcja_-_mikrobeta_instrument_manual.pdf). Findings are in MICROBETA_FORMAT.md, "From the MicroBeta2 instrument manual".
- [x] Weighted / 4-PL fit (OPEN_QUESTIONS #9). Comparison in docs/FIT_STUDY.md. Decision: the workbook's log-logit OLS stays the default; `CurveModel` setting with weighted log-logit, 4-PL and weighted 4-PL (Settings tab, CLI `--model`, model named in the report, `AlternativeModel` notice, 4-PL curve drawn on the chart). Spec SPREADSHEET_SPEC.md §9; cross-checked against the Python study in the golden test.
- [x] Move Rust-generated texts (issues, report labels) into a catalogue so added languages also cover them
- [ ] Run CI on GitHub (remote: github.com/Emil-Wozniak-Shared/beta-examination; the workflow now also triggers on `master`), then fix any Windows/macOS-specific issues
- [ ] macOS code signing / notarisation, and a Windows installer signature (optional)
- [x] Native PDF export. `export::pdf` with `krilla` (not typst: one report does not need a typesetting system). A4 report (portrait) and QC history (landscape); own layout pass with page breaks, repeated headers, shrinking wide tables, severity colours, chart and page numbers. Embedded Liberation Sans (OFL) with DejaVu Sans fallback for ∅/∉. GUI *Save report (PDF)* (toolbar, Report tab, QC history), CLI `--pdf` (also `beta-cli history --pdf`). Tests: `crates/beta-io/tests/pdf.rs` (on-page layout, glyph coverage of every catalogue text, real runs).
- [x] Backlog from ROADMAP: Levey–Jennings QC history. `beta_core::trend` (metrics, target, z, Westgard 1-2s/1-3s/2-2s/R-4s/4-1s/10x; SPREADSHEET_SPEC §10), `beta_io::history` (`qc-history.json`, table, notes, CSV/HTML), a *QC history* tab (also on the start screen) and `beta-cli history` / `--history`. **Assumptions to confirm:** control levels are blocks of consecutive K tubes; runs are added explicitly, not on every save; counter files added in bulk use the first layout.
- [x] Add rerun after change. Interpreted as: changing *Sample replicates* regroups at once (roles, doses, labels and exclusions kept), and changing the empty-position limit re-detects the empty tail (`Assay::redetect_empty_tail`). Edits were already recalculated live. **Confirm the interpretation.** Other possible meanings: reload the counter file when it changes on disk, or re-detect after NSB edits.
- [x] Add multiple profiles (1: 2T,2NSB,2O,2SAMPLE; 2: 3T,2NSB,2O,3SAMPLE and more). Built-in presets "Profil 1" and "Profil 2", plus a profile editor on the Run tab (T/NSB/B0 counts, standard doses and replicates, unused after standards, sample replicates) and **Save as profile** (this also covers the former "Save current layout as template"). **Assumption to confirm:** both presets use the cortisol standards 1.25–80 ng/ml in duplicate.
