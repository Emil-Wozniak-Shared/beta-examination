# Spreadsheet specification — `A16_244.xlsx`

Reverse-engineered from the formulas in `docs/A16_244.xlsx` (identical formulas in
`docs/results/kortyzol A16_244.xlsx`). The app needs to reproduce this logic and fix
the defects listed in §7.

The assay is a **competitive RIA** (radioimmunoassay): tritium (H-3) counted on a
PerkinElmer/Wallac **MicroBeta** counter, here for **cortisol (kortyzol), sheep (owce)**.
The standard curve uses a **log-logit** fit: `logit(%B/B0) = a + b·log10(dose)`.

All numbers quoted below come from the A16_244 run and serve as **golden test values**.
An independent re-computation in Python matched them to ~1e-15.

---

## 1. Sheet `Mel8V09`: inputs

| Range | Meaning | Example |
|---|---|---|
| `A1` / `A2` / `C2` | Method ("RIA"), analyte ("Kortyzol"), species ("Owce") | |
| `B2` | Assay date, Excel serial (43473 = 2019-01-08) | |
| `A7:C8` | Tubes 1–2 **Total** (T) cpm | 1976, 1982 |
| `A9:C10` | Tubes 3–4 **Bg** (NSB, non-specific binding) cpm | 32, 36 |
| `A11:C13` | Tubes 5–7 **Bo** (B0, zero standard / max binding) cpm | 458, 459, 447 |
| `A16:C29` | Tubes 8–21: **standards**. `B` = dose [ng/ml], `C` = cpm, in duplicates | 1.25, 2.5, 5, 10, 20, 40, 80 |
| `A44:B403` | **Samples**: tube no. (`A`), cpm (`B`) | tube 25 → 219 cpm |
| `D44:D…` | Dilution factor per tube, default 1. Each cell is `=D(row-1)`, so a change propagates down to every following tube. | 1 |
| `I44:I…` | Free-text sample label, placed on the first tube of a group | `53F`, `54K`, `K1` |

The tube numbers in the sheet don't always match counter positions. In A16_244 the
counter's tube 3 (Bg = 49 cpm, an outlier) was **dropped by hand** and the remaining
tubes were renumbered. Tubes 23–24 (512, 536 cpm) aren't used anywhere; see
OPEN_QUESTIONS.md. Sample tube numbers (25…) do match the counter's `Unk_n` index.

## 2. Group statistics: copied block `E13:I21`

`E14:G…` mirror `A:C` (`=A7`, `=B7`, `=C7`, …).

| Cell | Formula | Meaning | Value |
|---|---|---|---|
| `H14` / `I14` | `AVERAGE(G14:G15)` | mean Total **T** | 1979 |
| `H15` | `STDEV(G14:G15)*100/H14` | CV% T | 0.214 |
| `H16` / `I16` | `AVERAGE(G16:G17)` | mean **Bg** | 34 |
| `H17` | CV% Bg | | 8.319 |
| `H18` / `I18` | `AVERAGE(G18:G20)` | mean **Bo** | 454.667 |
| `H19` | CV% Bo | | 1.464 |
| `J18` | `I18-I16` | **Bo − Bg** (net max binding) | 420.667 |

`STDEV` is the sample standard deviation (n−1). Every CV% is `100·SD/mean`.

## 3. Calibration curve: `E22:J37`

For each standard tube *i* (rows 23–36):

| Col | Formula | Meaning |
|---|---|---|
| `H` | `(cpm − Bg)·100 / (Bo − Bg)` | **%B/B0** (net binding) |
| `I` | `LOG10(dose)` | x |
| `J` | `LOG10(H / (100 − H))` | **logit**, y |
| `J37` | `SUM(J23:J36)` | sum of logits (diagnostic only) |

## 4. Regression: `L17:S47`

The points are copied to `M25:N38` (`M = I`, `N = J`). Ordinary least squares, **n = 14**:

| Cell | Formula | Value |
|---|---|---|
| `N18` N | `COUNT(M25:M40)` | 14 |
| `N19` **b** (slope) | `(n·Σxy − Σx·Σy) / (n·Σx² − (Σx)²)` | −1.040302836 |
| `N20` **a** (intercept) | `Σy/n − b·Σx/n` | 0.994582781 |
| `N21` **r** | `CORREL(x, y)` | −0.993442394 |
| `O19` SD(b) | `sqrt( ((n·Σy²−(Σy)²)/(n·Σx²−(Σx)²)) · (1−r²) / (n−2) )` | 0.034562167 |
| `O20` SD(a) | `sqrt( SD(b)² · Σx² / n )` | 0.040342744 |
| `R19:R21` | copies of a, b, r used by the other formulas | |

### 4.1 Inverse prediction (readout)

The key formula, used for standards (`O25:O38`) and every sample (`C44:C…`):

```
%B   = (cpm − Bg)·100 / (Bo − Bg)
dose = 10 ^ ( (log10(%B / (100 − %B)) − a) / b )
```

### 4.2 Back-fit quality of the standards: `O24:S38`, `P45:R47`

| Col | Formula | Meaning |
|---|---|---|
| `O` | readout of the standard's own cpm | back-calculated dose "Odczyt" |
| `P` | 1…7 | standard (point) number |
| `Q` (odd rows) | `100·STDEV(O_i:O_i+1)/AVERAGE(...)` | CV% of the back-calculated duplicate |
| `R` | `(O − dose)·100/dose` | **Delta%**: recovery error |
| `S` | `O / dose` | recovery ratio |
| `Q45` / `Q46` | mean / SD of the `Q` column | 16.787 / 9.610 |
| `R45` / `R46` | mean / SD of the `S` column | 1.01336 / 0.17867 |
| `R47` "Błąd odczytu" (readout error) | `R46·100/R45` | 17.631 % |

### 4.3 Characteristic points (ED values): `L44:O47`

`dose = 10^((logit(p) − a)/b)` for p = 80, 50, 20 %:
**B80 = 2.38405**, **B50 = 9.03756**, **B20 = 34.25993** ng/ml.

### 4.3a Charts of `Mel8V09`

* **"Krzywa kalibracyjna"**: scatter of `N25:N40` (logit) against `M25:M40` (log10 dose)
  with a linear Excel trendline showing its equation and R². Axes are fixed at x 0…4 and
  y −1.2…0.8, so points outside are cut off; the app scales the axes to the data, labels
  the x axis with the doses, and shows y = bx + a and R² = r² of §4 (4-PL: A–D, §9).
* **"Błąd odczytu KK"**: scatter of `R25:R40` (Delta %) against `P25:P40` (standard
  number), axes "Punkt krzywej wzorcowej" / "Różnica [%]". The app draws the same per tube,
  levels labelled with their dose, with a 0 % line; excluded tubes are shown as grey rings.

Geometry: `beta_io::chart::{calibration, backfit}`; drawn natively in the GUI, as SVG in
the HTML report and as vector graphics in the PDF. Test: `fixtures.rs::charts_of_a16_244`.

### 4.4 Scratch area `K52:M62`, `AG21:AH36`

`K52:M62` holds a step-by-step manual expansion of the readout formula for B44 ("real
point"). It's debugging only and doesn't need porting.
`AG21:AH36` ("p3", "p2") holds constant columns that nothing references. Their purpose is
unknown; see OPEN_QUESTIONS.md.

## 5. Summary block: `E2:P9` ("other data")

One column per group: F = Total, G = Bg, H = Bo, I…O = standards 1.25…80, P = extra.

| Row | Meaning | Formula (column X, group mean in row 5) |
|---|---|---|
| 2 | label / dose | |
| 3 | **% Bo** | `(X5 − Bg)·100/(Bo−Bg)`; for G: `G5·100/(Bo−Bg)` |
| 4 | **% T** | `(X5 − Bg)·100/T`; for F, G: `X5·100/T` |
| 5 | **Mean cpm** | `AVERAGE` of the group |
| 6 | **N** | `COUNT` of the group |
| 7 | **CV%** | `STDEV·100/mean` |
| 8, 9 | **Diff% from mean** for the 1st and 2nd replicate | `cpm·100/mean − 100` |
| `P3` | **Bo/T %** (net binding as % of Total) | `(Bo−Bg)·100/T` = 21.26 |
| `P6` | **NSB/T %** | `Bg·100/T` = 1.72 |

## 6. Samples: `A42:I403`

For each tube row *r*:

| Col | Formula |
|---|---|
| `C` | readout (§4.1) of `B` → ng/ml in the tube |
| `D` | dilution factor (default 1, inherited from the row above) |
| `E` | `C·D` → dilution-corrected concentration |
| `F` (first row of each pair) | `AVERAGE(E_r:E_r+1)` → **result, ng/ml** |
| `G` (first row of each pair) | `100·STDEV(E_r:E_r+1)/F` → **CV% of the duplicate** |
| `H` | pair number (meant to be 1,1,2,2,…) |

Samples are **duplicates**: the pairs are tubes (25,26), (27,28), and so on.

## 7. Sheet `Wydruk` (printout)

This is the report a scientist reads. Each row *k* (18…377) maps to `Mel8V09` row *k+26*.

* Header: method, analyte, date (`B2` is **`#REF!`**, broken).
* Regression parameters N, b±SD, a±SD, r.
* B80/B50/B20, the mean and SD of standard CV%, mean recovery ± SD, and readout error.
* Table: tube no. | **Uwagi** (remarks, manual) | ng/ml per tube | **Opis próby** (sample
  description, manual) | mean ng/ml | CV% | `G = MOD(ROW(),2)`, an AutoFilter helper that
  hides the second tube of each pair | `H` = copy of the mean | `I` = pair no. | `J` = group
  label (`53F`, `54K`, …) | `K` = manual flag `1` on some rows (meaning unknown).

## 8. Defects and gaps in the spreadsheet (the app must fix these)

| # | Where | Problem | Fix in app |
|---|---|---|---|
| D1 | `Mel8V09!O8:P9` | Diff%Mean for 80 ng/ml and column P divide by `$N$5` (the 40 ng/ml mean) instead of their own mean. The sheet shows −32.1 % where the correct value is **+6.47 %**. | Use each group's own mean. |
| D2 | `H6`, `H7` vs `H5` | N and CV of Bo use `G18:G21`, but the mean uses `G18:G20`. | Make all statistics operate on the same set of tubes. |
| D3 | `N19`/`N20` vs `N18`/`N21`/`O19`/`O20` | Slope and intercept use rows 25–38, while N, r and the SDs use 25–40. This works only because rows 39–40 are empty or text. | Use a single list of points. |
| D4 | `P4`, `P5`, `P7` | `#DIV/0!` (the "0" group is empty). | Omit empty groups and show "—". |
| D5 | samples `C`, `E`, `F`, `G` | When `cpm ≥ Bo` (%B ≥ 100) or `cpm ≤ Bg` (%B ≤ 0), `LOG` fails, giving **`#NUM!`/`#VALUE!`**. The error also wipes out the partner tube's pair mean (e.g. rows 390–393). | Flag the tube (`AboveB0` / `BelowNSB`), keep its cpm and %B, and compute the pair result from the valid tube with a warning. See ARCHITECTURE §5. |
| D6 | standards | The same log failure in a standard would break **the whole regression**. | Exclude the point automatically, flag it, and keep fitting. |
| D7 | rows 394–403 | Tubes 375–384 have cpm but **no formulas**. **Three sample pairs (375–380) are silently lost.** Tubes 381–384 look like trailing Bg/blank tubes. | The sample count comes from the data, not the template. |
| D8 | `H94…` | Pair numbering breaks after row 93 (25.72, 26.22, … from a bad fill). | Compute the pair index. |
| D9 | `Wydruk!B2` | The date shows `#REF!`. | Use assay metadata. |
| D10 | `Wydruk!I` | Odd rows hold literals 2, 4, 6… (hidden by the filter). | Generate the report from the model. |
| D11 | units | Standards are in ng/ml, but `O24` says "Odczyt [pg]". | Make units a single assay setting. |
| D12 | everywhere | Outliers are removed by deleting rows by hand. Nothing records which tube was removed (tube 3 in A16_244). | Keep an explicit per-tube "excluded" flag with a reason, saved with the project. |
| D13 | samples | No check for readouts **outside the standard range** (extrapolation below 1.25 or above 80 ng/ml), and no CV% threshold flag. | Add flags: `Extrapolated`, `HighCv` (threshold configurable). |
| D14 | QC | No acceptance criteria for r, Bo/T, NSB/T, or replicate Diff%. | Add configurable QC thresholds and highlight failures. |
| D15 | dilution | `D` inherits downward, so one edit silently changes every later tube. | Set dilution per sample (pair), with an explicit "apply to range" action. |

## 9. Optional curve models (not in the workbook)

**The default, and the reference for every golden value above, is the workbook's model
(§4): log-logit, ordinary least squares.** The owner's decision (OPEN_QUESTIONS #9) was:
"keep what was in the sample xlsx, that is the priority; the user may switch to a different
model". The other models are opt-in (Settings → *Standard curve model*, CLI `--model`).
Whenever one is active, the run gets an Info issue `AlternativeModel` and the report shows the
model's name. Background and comparison on real runs: `docs/FIT_STUDY.md`.

In every model, %B is computed as in §3 from the measured NSB and B0, and the standards used
are the same as in §4 (0 < %B < 100, dose > 0, not excluded).

| Model (`code`) | Fit | Inverse (readout) |
|---|---|---|
| Log-logit OLS (`ols`, default) | §4 | §4.1 |
| Log-logit weighted (`wls`) | the line of §4, weighted least squares with w = (p(1−p))²/cpm, p = %B/100 (1/var(logit) with Poisson counting error; constant factors dropped). SD(b) = √(s²/Sxxw), SD(a) = √(s²(1/Σw + x̄w²/Sxxw)), s² = Σw·res²/(n−2). r is the unweighted r of §4. | §4.1 |
| 4-PL (`4pl`) | %B = D + (A − D)/(1 + (dose/C)^B) by Levenberg–Marquardt, on the standards plus the non-excluded B0 tubes at dose 0. Start: A = mean %B of B0, B = 1, C = dose of the standard nearest mid-response, D = min %B − 0.25·(A − min %B). | dose = C·((A − D)/(%B − D) − 1)^(1/B). %B ≥ max(A, D) → `AboveB0` (below the curve); %B ≤ min(A, D) → `BelowNsb` (above the curve). |
| 4-PL weighted (`4pl-w`) | as 4-PL, weights 1/cpm² (constant CV) | as 4-PL |

* For the 4-PL models, `a`, `b` and `r` are the unweighted log-logit line (§4). `r` keeps the
  QC check `|r| ≥ min_abs_r` meaningful as a linearity check of the log-logit points. The
  report shows A, B, C (= ED50 of the fitted curve) and D instead of a and b.
* ED80/50/20 (§4.3), the back-fit (§4.2), extrapolation flags and samples use the active
  model's inverse unchanged.
* Because the 4-PL bottom D is fitted, not fixed at NSB, it can lie below 0 %B (A16_244: D ≈
  −5 %B). Tubes slightly below the NSB mean then get a number under 4-PL, where the log-logit
  models report "> max".
* Cross-check: `golden_a16_244.rs::alternative_models_match_fit_study` compares ED50, readout
  error and EC50 with the independent Python implementation (`docs/fit-study/fit_study.py`,
  which fits the 4-PL in cpm space) to a relative 1e-5.

## 10. QC history: Levey–Jennings and Westgard rules (not in the workbook)

Between-run QC, `beta_core::trend` (pure) and `beta_io::history` (storage). The workbook has no
equivalent. Each run in the history keeps one value per metric:

| Metric (`code`) | Value |
|---|---|
| ED50, ED20, ED80 (`ed50`, `ed20`, `ed80`) | §4.3 (dose at %B = 50/20/80), in the standards' unit |
| Slope b (`slope`) | `b` of §4 (also for 4-PL models, see §9) |
| \|r\| (`abs-r`) | \|r\| of §4 |
| B0/T % net, NSB/T % (`b0-t`, `nsb-t`) | §5 |
| Total / B0 mean cpm (`total-cpm`, `b0-cpm`) | group means of §2 |
| Readout error % (`readout-error`) | §4.2 |
| Control n (`control-n`) | mean readout (dilution 1) of the n-th block of consecutive control tubes (role K); excluded tubes and tubes without a readout are skipped |

A run that uses another run's curve (OPEN_QUESTIONS #12) keeps only its control values, so a
curve is never counted twice. Missing values are gaps: they are not plotted and break no rule.

**Target.** Either the mean and SD (Excel STDEV, n − 1) of the first *n* runs that have a value
(*n* = 0: all runs), or a fixed mean and SD entered by the user. With fewer than 2 values or
SD = 0 there are no z-scores and no rules.

**z-score** = (value − mean) / SD. **Westgard rules** are checked in run order over the runs
that have a value. A rule is reported at the run that completes the pattern:

| Rule | Violated when | Severity |
|---|---|---|
| 1-2s | \|z\| > 2 (and not > 3) | Warning |
| 1-3s | \|z\| > 3 | Error |
| 2-2s | this and the previous run both z > 2, or both z < −2 | Error |
| R-4s | this and the previous run on opposite sides beyond 2 SD | Error |
| 4-1s | this and the 3 previous runs all z > 1, or all z < −1 | Error |
| 10x | this and the 9 previous runs all on the same side of the mean (z ≠ 0) | Error |

Tests: `trend.rs` unit tests (each rule, gaps, degenerate input), `history.rs` tests and
`fixtures.rs::qc_history_from_real_runs` (every real run; A16_244's ED50 = 8.6666 as in §4.3).
