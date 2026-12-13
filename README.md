# Beta Examination

A free, cross-platform desktop app for evaluating **radioimmunoassay (RIA)** runs counted on
a **PerkinElmer/Wallac MicroBeta** β-counter. It replaces the Excel workbook
`docs/A16_244.xlsx`: it reads the counter's result file, fits the standard curve, calculates
sample concentrations, checks quality, and writes reports. Every questionable value is
highlighted and passed on; a problem never breaks the calculation.

Built with Rust and [Slint](https://slint.dev). Runs on Linux, Windows and macOS. The user
interface and reports are in Polish (default) and English, and further languages can be
added without touching the code.

Status: **v0.1**. The calculation reproduces the workbook to 1e-9 (golden tests), and the
workbook's defects are fixed (`docs/SPREADSHEET_SPEC.md` §8).

Licence: MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
The GUI uses Slint under its royalty-free licence; the PDF fonts are under the SIL OFL and
the Bitstream Vera licence. See [NOTICE.md](NOTICE.md).

---

## Contents
- [Features](#features)
- [Using the app](#using-the-app)
- [Command line](#command-line)
- [Installing](#installing)
- [Building from source](#building-from-source)
- [Development](#development)
- [Documentation](#documentation)

---

## Features

### Input
- **MicroBeta result files** (`.txt` export and `.P01`), with run id, protocol, counting time
  and CCPM values. Detector normalization runs are recognised and refused with an
  explanation; a file whose PLATES section disagrees with its COLUMNS table (hand-edited)
  gets a warning.
- **Cassettes as grids** (4×6, 8×12, 16×24): tubes shown by position and coloured by role and
  status. Unfilled cassette positions at the end of a run are detected by their background
  cpm and marked as empty (∅); low tubes inside a run get a warning.
- **Plate layouts (profiles)**: built-in *Kortyzol 24×16*, *Profil 1* (2 T, 2 NSB, 2 B0,
  samples ×2), *Profil 2* (3 T, 2 NSB, 2 B0, samples ×3) and *Samples only*. A profile editor
  sets the T/NSB/B0 counts, standard doses and replicates, unused tubes and sample
  replicates; **Save as profile** stores your own. Roles and doses can also be changed per tube.

### Calculation (same formulas as the workbook)
- Total, NSB, B0 and standard groups: mean, SD (Excel `STDEV`, n − 1), c.v. %, %B0, %T,
  Diff % of every replicate; net counts, B0/T and NSB/T.
- **Standard curve**: log-logit least squares, `logit(%B) = a + b·log10(dose)`, as in the
  workbook (default). Optional per run: weighted log-logit, 4-PL and weighted 4-PL
  (comparison in `docs/FIT_STUDY.md`); a non-default model is named in the report.
- ED80 / ED50 / ED20, back-fit of the standards (recovery, c.v., **readout error**).
- **Samples**: readout per tube, dilution, mean, c.v.; results outside the standards are
  marked (`< 1.25 (0.42)`, `> 80`) rather than silently extrapolated.
- **Units**: ng/ml by default; mass and molar units (pg/ml … µmol/l) with conversion using
  the molar mass.
- **Reusing a curve**: a samples-only run can use the calibration of another run or of an
  unmodified project.

### Quality control
- **Every issue is shown where it happens**: red = error, amber = warning, grey = excluded,
  with the reason in plain words (missing cpm, cpm ≥ B0, extrapolated, high c.v., replicate
  outlier, invalid dilution, standard dropped, …). The calculation continues with what is
  valid.
- **Acceptance criteria** (editable, can be saved as defaults): |r|, NSB/T, B0/T, c.v. of
  T/NSB/B0 and replicates, readout error, blank vs NSB.
- **Outlier suggestions** (Diff % or Dixon's Q test). Nothing is excluded automatically:
  exclusions are made by you, with a reason, and are saved.
- **QC history (Levey–Jennings)**: one line per run with ED50/ED20/ED80, slope, |r|, B0/T,
  NSB/T, Total and B0 cpm, readout error and control levels. Target from the first *n* runs
  or a fixed mean and SD; **Westgard rules** 1-2s, 1-3s, 2-2s, R-4s, 4-1s and 10x.

### Charts
- **Calibration curve**: logit(%B) of every standard tube against dose (log scale), the fitted
  curve, and its equation and R² like Excel's trendline.
- **Readout error of the standards**: deviation (Delta %) of each standard tube from its
  nominal dose, as in the workbook's second chart.
- Point at a marker for its tube and values; **click a marker to exclude or include the
  tube**. Charts are drawn natively and stay sharp on HiDPI screens.

### Output
- **PDF report** (A4, fonts embedded): header, QC, both charts, samples, calculation
  details, highlights and page numbers.
- **HTML report** for printing from the browser.
- **XLSX** with the *Wydruk* (printout) and calculation sheets, values and highlighted cells.
- **CSV** of the samples at full precision.
- **Project files** (`.beta.json`): the original counter file plus all your edits; results
  are recalculated whenever a project is opened.
- QC history as CSV, HTML or PDF.

---

## Using the app

1. **Open a run**: *Open run…* / *Otwórz pomiar…* (Ctrl+O) and choose the counter's `.txt`
   file, or *Open project…* for a saved project. A file can also be passed on the command line:
   `beta-examination run.txt`.
2. **Run tab** (*Pomiar*): check the metadata (fill in analyte, species, assay date), the
   cassette grids, and the plate layout. Pick a profile or edit it and **Apply layout**.
   Set the units, or reuse the curve of another run for a samples-only run.
3. **Tubes tab** (*Probówki*): change a tube's role or dose, exclude it with a reason, or
   accept the suggested outliers. Results update immediately.
4. **Curve tab** (*Krzywa*): regression parameters, ED values, back-fit, QC checks, the
   group summary and both charts. Click a point on a chart to exclude that standard.
5. **Samples tab** (*Próby*): sample labels, descriptions, remarks and dilutions (also for a
   range of samples at once); results with their issues.
6. **Report tab** (*Raport*): **Save report (PDF)**, **Print report…** (opens the HTML report
   in the browser, Ctrl+P), **Export XLSX** (Ctrl+E) or **Export CSV**.
7. **QC history tab** (*Historia QC*, also on the start screen): **Add current run** or
   **Add files…**, choose the analyte and metric, set the target, and read the Westgard
   flags. The history is kept in the configuration folder.
8. **Settings** (*Ustawienia*): QC thresholds, outlier rule, standard curve model, the
   empty-position limit, and the language. **Apply and save as default** makes them the
   default for new runs.
9. **Save** (Ctrl+S) writes a project file with all your edits.

The full guide (English and Polish) is in [docs/USER_GUIDE.md](docs/USER_GUIDE.md).

Configuration, saved profiles and the QC history live in the user's configuration folder:
`~/.config/beta-examination/` (Linux), `%APPDATA%\beta-examination\` (Windows),
`~/Library/Application Support/beta-examination/` (macOS).

---

## Command line

`beta-cli` evaluates a run without the GUI, prints the full evaluation and writes exports.
It is handy for batch processing and scripts.

```sh
# Evaluate a run, exclude tube 3, write PDF and XLSX
beta-cli docs/results/A16_244.txt --exclude 3 --pdf out.pdf --xlsx out.xlsx

# English output, 4-PL model, results in nmol/l (cortisol molar mass)
beta-cli run.txt --lang en --model 4pl --result-unit nmol/l --molar-mass 362.46

# Samples-only run using the curve of another run, saved as a project
beta-cli A16_340.txt --layout "Samples only" --reference A16_244.txt --save A16_340.beta.json

# Add the run to a QC history file
beta-cli run.txt --history qc.json

# QC history: build it from many runs and print the Levey–Jennings table
beta-cli history docs/results/*.txt --file qc.json --metric ed50 --baseline 20 --pdf qc.pdf
```

Main options (`beta-cli --help`, `beta-cli history --help` for all):

| Option | Meaning |
|---|---|
| `--layout <name\|file.toml>` | plate layout (`--list-layouts` lists the built-in ones) |
| `--exclude 3,10` | exclude tubes (reason "cli") |
| `--model ols\|wls\|4pl\|4pl-w` | curve model (default `ols`, as in the workbook) |
| `--outlier-rule off\|diff\|dixon` | outlier suggestions |
| `--unit`, `--result-unit`, `--molar-mass` | units of standards and results |
| `--reference <run.txt\|project.json>` | use another run's curve |
| `--pdf`, `--html`, `--xlsx`, `--csv`, `--save` | outputs |
| `--history <file.json>` | add the run to a QC history |
| `--lang pl\|en\|<code>` | output language |
| `--tubes` | also print the per-tube table |

---

## Installing

Download the latest build from [Releases](https://github.com/Emil-Wozniak-Shared/beta-examination/releases):

| File | System |
|---|---|
| `beta-examination_<version>_amd64.deb` | Debian, Ubuntu, Mint (`sudo apt install ./beta-examination_*.deb`) |
| `beta-examination-<version>-1-x86_64.pkg.tar.zst` | Arch Linux, Manjaro (`sudo pacman -U beta-examination-*.pkg.tar.zst`) |
| `beta-examination_<version>_x86_64.AppImage` | any Linux (`chmod +x` and run) |
| `beta-examination-<version>-windows-x64.zip` | Windows 10/11, portable: unzip and start `beta-examination.exe` |
| `beta-cli-<version>-linux-x86_64.tar.gz` | command-line tool for Linux (the Windows zip contains `beta-cli.exe`) |
| `SHA256SUMS` | checksums (`sha256sum -c SHA256SUMS --ignore-missing`) |

The programs are not code-signed yet, so Windows SmartScreen asks for confirmation on first
start ("More info" → "Run anyway").

### Publishing a release
Releases are built on a Linux machine and published with one script:
```sh
# 1. set the new version in Cargo.toml ([workspace.package] version), commit, push
# 2. build everything and publish v<version> on GitHub
scripts/release.sh               # or --draft, --build-only, --skip arch,windows, --help
```
It builds the Linux binaries in an Ubuntu 22.04 container (glibc 2.35, so they run on all
current distributions), packs them as `.deb`, AppImage and an Arch package (`makepkg`),
cross-builds the Windows zip, writes `SHA256SUMS`, and creates the GitHub release with notes
generated from the commits (or re-uploads the files if the release exists). Artifacts are
kept in `dist/v<version>/`.

Needs `podman` (or `docker`), `makepkg`, `clang` + `lld`, `cargo-xwin` (see
[Windows build on Linux](#windows-build-on-linux)) and the GitHub CLI logged in
(`gh auth login`). The first run builds the container image and takes longer.

A macOS build (`.app`, `.dmg`) needs a Mac: run the *Release* workflow by hand on GitHub
(Actions → Release → Run workflow, with the tag; if the tag does not exist yet, it is created on the chosen branch). It also adds an NSIS installer and `.msi`
for Windows.

---

## Building from source

### Requirements
- **Rust 1.95 or newer** (`rustup update stable`). Slint 1.19 needs 1.95.
- **Linux**: the Slint/winit system libraries, e.g. on Debian/Ubuntu
  `sudo apt-get install libfontconfig1-dev libxkbcommon-dev`
  (Arch: `fontconfig libxkbcommon`; Fedora: `fontconfig-devel libxkbcommon-devel`).
- **Windows / macOS**: nothing beyond Rust (MSVC build tools on Windows).

### Build and run
```sh
git clone https://github.com/Emil-Wozniak-Shared/beta-examination.git && cd beta-examination

cargo run --release -p beta-app                     # the GUI (binary "beta-examination")
cargo run --release -p beta-app -- run.txt          # the GUI, opening a file
cargo run --release -p beta-cli -- --help           # the command line tool

cargo build --release                               # binaries in target/release/
```

### Installers
```sh
cargo install cargo-packager --locked
cd crates/beta-app && cargo packager --release      # output in target/packages/
```

### Windows build on Linux
A portable Windows zip (`beta-examination.exe`, `beta-cli.exe`, licences) can be cross-built
on Linux with [cargo-xwin](https://github.com/rust-cross/cargo-xwin); no root rights are
needed, only `clang` and `lld`:
```sh
rustup target add x86_64-pc-windows-msvc
cargo install cargo-xwin --locked
scripts/package-windows.sh        # → target/packages/beta-examination-<version>-windows-x64.zip
```
On first use cargo-xwin downloads the Microsoft CRT and Windows SDK libraries into
`~/.cache/cargo-xwin`, which accepts Microsoft's licence for them. The C runtime is linked
statically, so the program needs no Visual C++ redistributable. Unzip and start
`beta-examination.exe`. You can test it under Wine:
`wine beta-examination.exe`.

---

## Development

### Layout
| Path | Contents |
|---|---|
| `crates/beta-core` | Pure calculation engine: data model, diagnostics, statistics (Excel semantics), curve models, QC, QC trends (Westgard). No I/O, no UI, never panics. |
| `crates/beta-io` | MicroBeta parser, layout templates (`templates/*.toml`), project files, curve reuse, QC history, chart geometry, exports (CSV, XLSX, HTML, PDF), embedded PDF fonts (`fonts/`) |
| `crates/beta-cli` | Command-line tool `beta-cli` |
| `crates/beta-app` | Slint desktop app `beta-examination` (`ui/*.slint`, `src/`) |
| `lang/` | Translations: `beta-app.pot` template and `<code>/LC_MESSAGES/beta-app.po` |
| `scripts/release.sh` | Builds all release artifacts and publishes them to GitHub (`scripts/release/`: container) |
| `scripts/package-windows.sh` | Windows zip cross-built on Linux |
| `docs/results/` | Real counter files used as fixtures (never modify them) |
| `tests/fixtures/` | Copies of selected runs for tests |

Dependencies point one way: `beta-app` / `beta-cli` → `beta-io` → `beta-core`. Details in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

### Rules of the project
- The math is specified in [docs/SPREADSHEET_SPEC.md](docs/SPREADSHEET_SPEC.md). When a
  formula changes, update the spec and the golden test together.
- `beta-core` stays pure and must not panic on any input: failures become
  `Computed { value: None, issues }` and travel on.
- Statistics follow Excel: `STDEV` is the sample SD (n − 1), `LOG` is base 10.
- Every user-facing text has an English key with a Polish entry in
  `lang/pl/LC_MESSAGES/beta-app.po` (and in `lang/beta-app.pot`); this covers `@tr("…")` in
  `.slint` files and texts generated in Rust. See [docs/TRANSLATING.md](docs/TRANSLATING.md).
- Never format machine-readable strings (e.g. path commands) from floats inside Slint: the
  Polish locale uses a decimal comma. Build them in Rust.
- Progress is tracked in [docs/TODO.md](docs/TODO.md); open decisions in
  [docs/OPEN_QUESTIONS.md](docs/OPEN_QUESTIONS.md).

### Checks (run before every commit; CI runs the same on Linux, Windows and macOS)
```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
The tests include golden values from the workbook (`crates/beta-core/tests/golden_a16_244.rs`),
property tests that random input never panics (`props.rs`), every real counter file end to
end (`crates/beta-io/tests/fixtures.rs`), the PDF layout and glyph coverage (`pdf.rs`), and
translation coverage (`i18n.rs`). Dev and test builds compile the PDF crates with
optimisation, so the PDF tests take seconds, not minutes.

### Checking the GUI headlessly
The app can render its tabs with Slint's software renderer, without a display:
```sh
BETA_SCREENSHOT_DIR=/tmp/shots cargo run -p beta-app -- tests/fixtures/A16_244.txt
magick /tmp/shots/tab-2.ppm /tmp/shots/tab-2.png      # ImageMagick, to view
```
This writes `tab-N.ppm` for every tab and runs a scripted set of edits (`edited-tab-N.ppm`,
4-PL, a chart click, profiles). Options:

| Variable | Effect |
|---|---|
| `BETA_SCREENSHOT_SIZE=1500x1300` | window size in logical pixels (default 1280x820) |
| `BETA_SCREENSHOT_SCALE=2` | HiDPI rendering |
| `BETA_SCREENSHOT_POINTER=439,130` | hover at that position on the Curve tab (`hover-tab-2.ppm`) |
| `BETA_SCREENSHOT_HISTORY=docs/results` | fill the QC history tab (`history-tab-5.ppm`); without a file argument, `history-only.ppm` |

Screenshot mode neither reads nor writes the user's configuration or QC history.

### Adding a language
Copy `lang/beta-app.pot` to `lang/<code>/LC_MESSAGES/beta-app.po`, translate, rebuild. The
language appears in *Settings* and in `beta-cli --lang <code>`, for the window and for every
generated text. See [docs/TRANSLATING.md](docs/TRANSLATING.md).

---

## Documentation
| File | Contents |
|---|---|
| [docs/USER_GUIDE.md](docs/USER_GUIDE.md) | User guide (EN/PL) |
| [docs/SPREADSHEET_SPEC.md](docs/SPREADSHEET_SPEC.md) | Every formula of the workbook, golden values, defects found, curve models, charts, QC history rules |
| [docs/MICROBETA_FORMAT.md](docs/MICROBETA_FORMAT.md) | Counter result file format |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, data model, error model, UI, persistence, build |
| [docs/FIT_STUDY.md](docs/FIT_STUDY.md) | Comparison of curve models on real runs |
| [docs/TRANSLATING.md](docs/TRANSLATING.md) | Adding a language |
| [docs/OPEN_QUESTIONS.md](docs/OPEN_QUESTIONS.md) | Decisions made with the scientists and owner |
| [docs/TODO.md](docs/TODO.md) | Task checklist |
| [docs/ROADMAP.md](docs/ROADMAP.md) | Phased plan |
| [docs/plan.md](docs/plan.md) | Original brief |
