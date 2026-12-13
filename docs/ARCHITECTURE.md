# Architecture

## 1. Goals and constraints

* Reproduce the `A16_244.xlsx` calculation exactly (golden values in SPREADSHEET_SPEC.md),
  fix its defects, and add the missing checks.
* **Never break.** One bad tube must not stop the run. Every invalid value is
  **highlighted** with a reason, and calculation **continues** with whatever is still valid.
* Rust + **Slint** UI. Build for Linux, Windows and macOS from one codebase.
* Scientists can use it for free. It runs offline and needs no installation privileges where possible.

## 2. Cargo workspace layout

```
beta-examination/
├── Cargo.toml                 # [workspace]
├── crates/
│   ├── beta-core/             # pure logic, no I/O and no UI; 100 % unit-testable
│   │   └── src/
│   │       ├── model.rs       # Tube, Role, Assay, Layout, Settings
│   │       ├── diag.rs        # Issue, Severity, Computed<T>
│   │       ├── stats.rs       # mean, sd (n-1), cv, diff%
│   │       ├── i18n.rs        # Lang + text catalogues compiled from lang/*.po by build.rs
│   │       ├── curve.rs       # %B, logit, curve models (log-logit OLS = workbook, WLS, 4-PL), inverse, ED-x
│   │       ├── units.rs       # unit list and conversion factors (mass ↔ molar)
│   │       ├── qc.rs          # acceptance thresholds and checks
│   │       ├── trend.rs       # QC history metrics, Levey–Jennings target/z, Westgard rules
│   │       └── calc.rs        # Assay -> Results (the whole pipeline)
│   ├── beta-io/               # file formats
│   │   ├── templates/*.toml   # built-in plate layouts
│   │   ├── fonts/             # Liberation Sans + DejaVu Sans, embedded in PDFs (OFL / Bitstream Vera)
│   │   └── src/
│   │       ├── microbeta.rs   # .txt / .P01 parser (MICROBETA_FORMAT.md)
│   │       ├── project.rs     # save/load project (.beta.json via serde)
│   │       ├── layout.rs      # layout templates (TOML)
│   │       ├── reference.rs   # reuse the standard curve of another run/project
│   │       ├── chart.rs       # chart geometry (shared by GUI and HTML/SVG), incl. Levey–Jennings
│   │       ├── history.rs     # QC history file (qc-history.json), tables, notes, HTML page
│   │       ├── text.rs        # report labels (via Lang::tr), number formatting
│   │       └── export/        # report model → csv, xlsx (rust_xlsxwriter), html, pdf (krilla)
│   ├── beta-cli/              # command-line evaluation and exports
│   └── beta-app/              # Slint GUI binary "beta-examination"
│       ├── build.rs           # slint-build + bundled translations from lang/
│       ├── ui/*.slint         # views (app.slint, widgets.slint, history.slint)
│       └── src/
│           ├── main.rs        # state, callbacks, dialogs
│           ├── bridge.rs      # core Results / report tables -> Slint models
│           ├── config.rs      # per-user config + user templates
│           ├── history.rs     # QC history tab (QcHistory global)
│           └── shot.rs        # headless screenshots (software renderer)
├── lang/                      # beta-app.pot + <code>/LC_MESSAGES/beta-app.po (docs/TRANSLATING.md)
├── tests/fixtures/            # copies of docs/results/*.txt + expected values
└── docs/
```

Dependencies only point one way: `beta-app`/`beta-cli` → `beta-io` → `beta-core`. `beta-core` has no
heavy dependencies (only `serde` behind a feature), so a CLI (`beta-cli`) or a web/WASM
front end could be added later.

## 3. Data model (`beta-core::model`)

```rust
enum Role { Total, Nsb /*Bg*/, B0, Standard { dose: f64 }, Sample, Control, Blank, Unused, Empty }

struct Tube {
    index: u32,             // counter tube number (Unk_n)
    position: String,       // A01
    cpm: Option<f64>,       // CCPM1; None if missing or unparsable
    count_err_pct: Option<f64>,
    role: Role,
    excluded: Option<String>, // manual exclusion with a reason (fixes D12)
}

struct SampleGroup {        // usually a duplicate pair
    tubes: Vec<u32>,
    label: String,          // "53F"
    description: String,    // "Opis próby"
    remarks: String,        // "Uwagi"
    dilution: f64,          // per group (fixes D15)
}

struct Assay {
    meta: AssayMeta,        // method, analyte, species, date, run id, protocol, unit
    tubes: Vec<Tube>,
    samples: Vec<SampleGroup>,
    settings: Settings,     // QC thresholds, error policies
}
```

`calc::run(&Assay) -> Results` is a **pure function**. The UI calls it again after every
edit. At 384 tubes it takes microseconds, so no incremental engine is needed.

## 4. Plate layout

The tube-role assignment comes from a **layout template**, a TOML list of
`{range, role, dose}` entries. The default template is "Kortyzol 24×16", taken from A16_244:
tubes 1–2 T, 3–5 Bg, 6–8 B0, 9–22 standards 1.25…80 in duplicate, 23–24 Unused, 25…
samples in pairs. Then `detect_empty` marks the unfilled cassette positions at the end as
`Empty` (cpm below the NSB mean and `Settings::empty_max_cpm`; OPEN_QUESTIONS #1, #2). The user can pick a template and then fix up individual
tubes in the UI. A role mismatch is a warning, not an error.

Built-in templates: Kortyzol 24×16, Profil 1 (2 T, 2 NSB, 2 B0, samples ×2), Profil 2
(3 T, 2 NSB, 2 B0, samples ×3) and Samples only. A layout whose blocks follow the fixed
order T → NSB → B0 → standards → unused has an editable form, `layout::Profile`
(`Layout::to_profile` / `Layout::from_profile`). The Run tab edits that form and saves it as
a user template (`<config>/templates/<name>.toml`). Layouts with any other block order are
TOML-only.

Reruns without a reset: changing the sample replicates calls `Assay::regroup_samples`, and
changing `empty_max_cpm` calls `Assay::redetect_empty_tail`. Roles, doses and exclusions are
kept. Only **Apply layout** resets roles and doses.

## 5. Error model: "highlight and pass further"

```rust
enum Severity { Info, Warning, Error }
struct Issue { code: IssueCode, severity: Severity, message: String }  // i18n by code

struct Computed<T> {
    value: Option<T>,       // None = could not be computed
    issues: Vec<Issue>,     // every reason, inherited from inputs plus its own
}
```

Rules:
1. Primitive operations never panic. A NaN or infinite result becomes `value: None` plus an Issue.
2. **Aggregates use the valid members.** The mean of a pair with one invalid tube is the
   other tube's value, with a `PartialGroup` warning. The inputs' issues are copied onto the
   result, so the UI can show *why* a sample is yellow or red.
3. Tube-level failures and their policies:

| Condition | Code | Default handling |
|---|---|---|
| `cpm` missing | `MissingCpm` | Error. Tube skipped. |
| `%B ≥ 100` (cpm ≥ B0) | `AboveB0` | Error. No numeric readout. Report "< lowest standard" (or "< LoD"). |
| `%B ≤ 0` (cpm ≤ NSB) | `BelowNsb` | Error. Report "> highest standard" (or "> max"). |
| readout < lowest standard or > highest standard | `Extrapolated` | Warning. Value kept and shown with its bound, e.g. `< 1.25 (0.422)`. |
| pair CV% > threshold (default 15 %) | `HighCv` | Warning. |
| outlier by the selected rule (Diff % or Dixon Q95) | `ReplicateOutlier` | Warning, with a suggestion to exclude. |
| tube manually excluded | `Excluded` | Info. Ignored in every statistic. |

4. Curve-level failures. A standard with an invalid logit is dropped from the fit
   (`StandardDropped`). If fewer than 3 points remain, the curve is `None` and every sample
   gets `NoCurve`. The table still shows cpm and %B.
5. QC checks (configurable; defaults to be agreed with the scientists): |r| ≥ 0.98;
   NSB/T ≤ x %; B0/T within a range; CV of T/NSB/B0 ≤ y %; recovery error ≤ z %.

## 6. Calculation pipeline (`calc::run`)

```
tubes ─► group stats (T, NSB, B0, each standard)  [mean, N, SD, CV, Diff%, %T, %B0]
      ─► net = B0 − NSB  (error if ≤ 0 → NoCurve)
      ─► standards: %B, log10(dose), logit ─► OLS fit {a, b, r, SD(a), SD(b), n}
      ─► back-fit: readout, Delta%, ratio, pair CV ─► means and SD, readout error
      ─► ED80 / ED50 / ED20
      ─► samples: per tube %B → readout → × dilution ; per group mean, CV, flags
      ─► QC verdicts
```

The formulas themselves are in SPREADSHEET_SPEC.md §2–§6. The spreadsheet's exact
semantics apply: STDEV uses n−1 and logs are base 10.

## 7. UI (Slint)

Tabs and views:
1. **Import**: open a `.txt`, show run metadata, pick a layout template, and see the plate grid colour-coded by role.
2. **Tubes**: an editable table (role, dose, exclude with reason). Values are highlighted live.
3. **Curve**: summary block (§5 of the spec), regression parameters, ED values, back-fit
   table, and the workbook's two charts: the calibration curve (logit vs log dose, points by
   status, fitted curve, equation and R²) and the back-fit deviation per standard tube. The
   geometry comes from `beta_io::chart` (`Charts { calibration, backfit }`). The GUI draws
   it natively (`Chart` in widgets.slint: Slint `Path` and elements, a `ChartData` struct
   built in Rust, hover readout, click → `chart-point-clicked(tube)` toggles exclusion); the
   HTML report draws the same geometry as SVG and the PDF as vector graphics.
4. **Samples**: label, description, dilution, per-tube ng/ml, mean, CV, and an issue icon with a tooltip.
5. **Report**: a preview of the `Wydruk` printout, with export to PDF / XLSX / CSV.

Highlight colours: red = Error, amber = Warning, grey italic = excluded.
UI language: Polish by default, English, and any language added under `lang/`. One gettext
catalogue per language serves both the Slint `@tr()` strings and the texts generated in Rust
(issues, QC/model names, report labels). `beta-core/build.rs` compiles the catalogues into
static tables, and `Lang::tr` looks up an English text, falling back to English.

## 8. Persistence and export

* Project file `*.beta.json`: the raw counter file is embedded verbatim, plus layout,
  exclusions, labels and settings. Results aren't stored; they're recomputed on load,
  so the file always reflects the current logic. A schema version field is included.
* XLSX export with `rust_xlsxwriter`: sheets matching `Wydruk` and `Mel8V09`, containing
  **values** and the error cells highlighted.
* Report: a self-contained HTML file (`export::html`) that opens in the browser, and a native
  PDF (`export::pdf`, A4). The PDF is laid out in Rust: pages of drawing operations with
  wrapping, repeated table headers, shrinking of wide tables and page numbers, then drawn with
  `krilla`. Liberation Sans is embedded and subset, with DejaVu Sans for symbols it lacks
  (∅, ∉). All exporters render one renderer-independent model (`export::report`), so XLSX,
  CSV, HTML, PDF and the in-app report always agree. The QC history has an HTML and a PDF
  page too (A4 landscape).
* Dev and test builds optimise `krilla` and its font/compression crates
  (`[profile.dev.package.*]` in the workspace `Cargo.toml`); unoptimised, a report takes ~9 s.
* QC history `qc-history.json` in the config folder (`beta_io::history`): one entry per run
  (run id + source file name) with the metric values, not the raw data, plus the chosen
  target. The GUI adds runs explicitly (*Add current run*, *Add files…*); the CLI uses
  `--history <file>` or `beta-cli history --file <file>`. Screenshot mode keeps the history
  in memory only.

## 9. Cross-platform build and distribution

* Slint backend: `winit` with the femtovg renderer (the software renderer is the fallback, for old GPUs or VMs).
* CI on GitHub Actions with an `ubuntu-latest`, `windows-latest` and `macos-latest` matrix:
  fmt, clippy, tests, and a release build.
* Packaging: `cargo-packager` (metadata in `crates/beta-app/Cargo.toml`), producing an AppImage/.deb, an NSIS/MSI and a .dmg; see `.github/workflows/release.yml`.
  macOS builds need a universal binary; unsigned is acceptable at first, with notarisation optional.
* **Licensing**: the app is MIT OR Apache-2.0. Slint is used under its Royalty-free 2.0
  licence, which requires attribution (the `AboutSlint` widget in Settings). The only other
  non-permissive dependency is `option-ext` (MPL-2.0, unmodified). See NOTICE.md.

## 10. Testing strategy

* `beta-core` unit tests for each formula.
* **Golden test**: parse `A16_244.txt`, apply the A16_244 layout with tube 3 excluded,
  and assert every value from SPREADSHEET_SPEC.md (a, b, r, SDs, ED points, Q45/R45/R47,
  each sample readout) to 1e-9. Defect-affected cells assert the *corrected* value.
* Run the parser over every file in `docs/results`: no panics, correct tube count.
* Property tests (`proptest`): random cpm never panics, and readout(%B(dose)) ≈ dose.
* GUI smoke test: `BETA_SCREENSHOT_DIR=dir beta-examination A16_244.txt` renders every tab
  headlessly with the software renderer, then drives scripted edits through the UI callbacks
  (exclude tube 3, change a dilution, relabel, change a role) and renders again. CI
  uploads the images.
