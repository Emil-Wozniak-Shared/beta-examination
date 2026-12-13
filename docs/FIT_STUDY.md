# Fit model study (OPEN_QUESTIONS #9)

**Decision (owner):** "keep what was in the sample xlsx, that is the priority; the user may
switch to a different model". The app therefore keeps log-logit OLS (the workbook) as the
default and offers the other three models as an opt-in setting (Settings → *Standard curve
model*, CLI `--model ols|wls|4pl|4pl-w`). This is option B below; the specification is in
SPREADSHEET_SPEC.md §9. To reproduce, run
`python3 docs/fit-study/fit_study.py` (pure Python, no packages; the output below is pasted
from it). The script checks that its OLS fit reproduces the workbook on A16_244 with tube 3
excluded (b = −1.04030283575261, a = 0.994582780885827).

## What was compared

| Model | Fit | Weights |
|---|---|---|
| `ols` | logit(%B) = a + b·log10(dose); %B from the measured NSB and B0 (current app = workbook) | none |
| `wls` | same line | 1/var(logit), from Poisson counting error: (p(1−p)(B0−NSB))² / cpm |
| `4pl` | cpm = D + (A − D) / (1 + (dose/C)^B); B0 tubes enter at dose 0, NSB is not used | none |
| `4pl_w` | same 4-PL | 1/cpm² (constant CV) |

**Runs:** the 8 runs in `docs/results` whose layout contains the cortisol calibration:
A16_244, 342, 343, 348, 349, 353 (Kortyzol layout), A16_347 (T at positions 1 and 5) and
A16_367 (2 T, 2 NSB, 2 B0, 2 empty positions, standards from position 9). The doses are
assumed to be 1.25…80 ng/ml in duplicate. No tubes are excluded, except in the extra
"A16_244 (tube 3 excl.)" row. A16_358/372/373/414 use a different standard series
(unknown doses) and A16_359/378 have irregular layouts, so they are left out.

**Metrics:**
* *Readout error*: the workbook's *Błąd odczytu*, the CV % of the back-fit recoveries.
* *Bias*: |back-fit / nominal − 1| per standard level.
* *LOLO* (leave one level out): each interior level (2.5–40) is removed, the curve is
  refitted, and that level is predicted. This is the fairest test, because a model with more
  parameters always fits its own points better.
* *Sample effect*: how much the sample results would change compared with today's OLS.

## Findings

1. **No model is clearly better out of sample.** Median LOLO error: OLS 16.2 %, WLS 19.3 %,
   4-PL 18.3 %, weighted 4-PL 18.4 %. Median readout error: 27.0 / 27.0 / 27.8 / 30.9 %. In
   A16_244, 4-PL is better (LOLO 5.0 % vs 8.4 %), but that does not hold across the runs.
2. **The dominant error is in the standards, not in the model.** Every model shows the same
   zig-zag per level. 2.5 ng/ml reads high in 7 of 8 runs (+19 % or more in five), and
   10 ng/ml reads low in all 8 (−0.5 … −55 %). A different curve shape cannot remove that. It suggests checking how the 2.5, 5
   and 10 ng/ml standards are prepared (dilution series).
3. **Log-logit slightly misfits the top of the curve.** At 80 ng/ml, OLS reads +4…+18 % in
   7 of 8 runs, while 4-PL reads −2…−7 % in six of them. Samples near the upper end of the range are
   therefore slightly overestimated by OLS.
4. **Weighting does little to the line.** WLS changes in-range samples by a median of
   1–4 % in the good runs (A16_244/343/348/347), but its LOLO is worse.
5. **Switching to 4-PL shifts results systematically.** In-range samples move by a median
   of 3–9 % (20 % in the hand-edited A16_349), and ED50 is higher in 6 of 8 runs (up to
   +12 %, and +24 % in A16_349). Results would therefore not be
   comparable with historical (workbook) results without a note.
6. **Side observation: most runs fail the default QC readout-error limit (20 %) whatever the
   model.** A16_244 (19.1 %), A16_347 (13.0 %) and A16_348 (17.5 %) pass; A16_343, 353 and
   367 are at 27–32 %,
   and A16_349 (hand-edited file) is at 89 %. Either the limit is strict for this assay, or
   finding 2 is real.

## Options for the decision

| Option | For | Against |
|---|---|---|
| **A. Keep log-logit OLS only** (current) | identical to the workbook and to historical results; best LOLO here | small overestimate near 80 ng/ml |
| B. OLS default + 4-PL as a Settings option | lets you check curvature run by run; better top end | results differ by 3–9 %; the report must say which model was used |
| C. Switch to weighted fits | statistically "proper" counting weights | no measurable gain on these data |

My reading of the data: **A**, possibly with **B** as an option later. Whatever is chosen,
finding 2 (standard preparation) affects accuracy more than the choice of model.

---

### Back-fit of the standards

Readout error = CV % of back-fit recoveries (the workbook's *Błąd odczytu*). Bias = |back-fit/nominal − 1| per level, mean and max over the 7 levels. LOLO = leave one interior level out, mean |error| %.

| Run | ols readout err % | wls readout err % | 4pl readout err % | 4pl_w readout err % | ols mean/max bias % | wls mean/max bias % | 4pl mean/max bias % | 4pl_w mean/max bias % | ols LOLO % | wls LOLO % | 4pl LOLO % | 4pl_w LOLO % |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| A16_244 | 19.1 | 19.2 | 15.6 | 15.8 | 9.5 / 16.2 | 9.6 / 23.3 | 3.8 / 8.3 | 3.9 / 9.2 | 8.4 | 7.0 | 5.0 | 5.2 |
| A16_244 (tube 3 excl.) | 17.6 | 17.6 | 15.6 | 15.8 | 7.6 / 13.9 | 7.7 / 17.3 | 3.8 / 8.3 | 3.9 / 9.2 | 6.6 | 6.1 | 5.0 | 5.2 |
| A16_342 | 48.9 | 47.8 | 49.6 | 50.8 | 32.6 / 98.2 | 24.7 / 65.8 | 39.2 / 113.4 | 43.7 / 110.9 | 52.7 | 33.8 | 72.8 | 60.1 |
| A16_343 | 26.6 | 26.7 | 26.7 | 27.5 | 12.0 / 19.2 | 12.3 / 21.9 | 6.9 / 19.4 | 6.8 / 18.6 | 13.4 | 15.4 | 14.0 | 12.6 |
| A16_348 | 17.5 | 17.5 | 18.1 | 18.0 | 12.7 / 35.3 | 13.3 / 34.1 | 12.5 / 34.2 | 12.6 / 32.7 | 18.9 | 20.5 | 22.6 | 22.0 |
| A16_349 | 89.1 | 82.5 | 106.1 | 107.6 | 37.6 / 123.3 | 46.8 / 63.8 | 39.6 / 137.2 | 38.9 / 215.1 | 30.5 | 54.9 | 38.8 | 30.8 |
| A16_353 | 32.0 | 34.1 | 33.5 | 34.3 | 9.1 / 29.4 | 16.1 / 31.2 | 9.9 / 23.2 | 10.9 / 33.6 | 12.6 | 18.2 | 13.9 | 14.7 |
| A16_347 | 13.0 | 13.3 | 13.2 | 13.4 | 5.2 / 11.4 | 5.7 / 12.8 | 5.1 / 6.7 | 4.6 / 11.3 | 6.3 | 7.2 | 7.9 | 7.4 |
| A16_367 | 27.5 | 27.3 | 29.0 | 34.5 | 12.9 / 28.8 | 14.0 / 23.1 | 12.3 / 33.3 | 12.4 / 41.7 | 20.2 | 20.7 | 23.1 | 24.5 |
| **median (8 runs)** | **27.0** | **27.0** | **27.8** | **30.9** | **12.4** | **13.7** | **11.1** | **11.7** | **16.2** | **19.3** | **18.3** | **18.4** |

### Effect on sample results compared with OLS

Sample tubes that OLS reads inside the standard range (1.25–80). Median and 95th percentile of |difference| %, tubes differing by more than 10 %, and tubes that move in or out of the standard range.

| Run | tubes | wls median / p95 % | 4pl median / p95 % | 4pl_w median / p95 % | wls >10 % | 4pl >10 % | 4pl_w >10 % | wls in/out | 4pl in/out | 4pl_w in/out |
|---|---|---|---|---|---|---|---|---|---|---|
| A16_244 | 274 | 4.2 / 4.9 | 7.8 / 11.0 | 6.8 / 9.1 | 0 | 80 | 0 | 0 | 1 | 1 |
| A16_244 (tube 3 excl.) | 274 | 3.1 / 3.1 | 6.1 / 8.3 | 5.0 / 6.5 | 0 | 0 | 0 | 0 | 1 | 1 |
| A16_342 | 1 | 22.1 / 22.1 | 8.6 / 8.6 | 6.7 / 6.7 | 1 | 0 | 0 | 0 | 0 | 0 |
| A16_343 | 293 | 1.3 / 2.7 | 7.1 / 11.5 | 6.3 / 9.8 | 0 | 68 | 14 | 2 | 14 | 15 |
| A16_348 | 291 | 1.2 / 2.1 | 4.6 / 7.0 | 3.2 / 7.6 | 0 | 0 | 0 | 2 | 4 | 5 |
| A16_349 | 222 | 9.1 / 26.6 | 20.1 / 24.9 | 15.3 / 42.1 | 105 | 184 | 144 | 3 | 3 | 2 |
| A16_353 | 117 | 6.2 / 12.0 | 7.0 / 8.1 | 5.9 / 9.2 | 20 | 1 | 5 | 1 | 1 | 1 |
| A16_347 | 207 | 2.3 / 4.9 | 4.2 / 5.6 | 4.3 / 6.8 | 0 | 0 | 0 | 0 | 2 | 0 |
| A16_367 | 8 | 1.7 / 10.4 | 3.2 / 5.0 | 10.6 / 15.3 | 1 | 0 | 5 | 1 | 0 | 2 |

### Signed back-fit bias per dose level (median over the 8 runs, %)

Back-fit of each level's mean cpm. A pattern of the same sign at both ends means the model's shape does not match the data.

| Model | 1.25 | 2.5 | 5 | 10 | 20 | 40 | 80 |
|---|---|---|---|---|---|---|---|
| ols | +3.3 | +24.0 | -11.8 | -12.7 | +2.4 | +0.9 | +12.0 |
| wls | +0.9 | +14.8 | -9.2 | -12.7 | +1.9 | +2.8 | +14.8 |
| 4pl | +1.4 | +20.6 | -7.8 | -7.7 | +6.9 | +3.1 | -3.0 |
| 4pl_w | -2.1 | +15.7 | -8.1 | -8.6 | +4.9 | -0.6 | -1.0 |

### ED50 (ng/ml, at the cpm halfway between measured NSB and B0) and 4-PL slope

| Run | ols ED50 | wls ED50 | 4pl ED50 | 4pl_w ED50 | 4pl slope B | 4pl_w slope B |
|---|---|---|---|---|---|---|
| A16_244 | 8.67 | 9.05 | 9.48 | 9.36 | 0.963 | 0.985 |
| A16_244 (tube 3 excl.) | 9.04 | 9.32 | 9.70 | 9.58 | 0.963 | 0.985 |
| A16_342 | 32.93 | 28.81 | 32.52 | 30.46 | 1.114 | 1.254 |
| A16_343 | 14.61 | 14.75 | 16.32 | 15.96 | 0.839 | 0.909 |
| A16_348 | 10.47 | 10.53 | 11.05 | 10.79 | 1.022 | 1.050 |
| A16_349 | 7.83 | 6.88 | 9.67 | 9.78 | 0.764 | 1.626 |
| A16_353 | 5.92 | 5.46 | 5.94 | 5.65 | 0.949 | 0.917 |
| A16_347 | 10.56 | 10.74 | 11.15 | 10.97 | 1.068 | 1.176 |
| A16_367 | 12.84 | 12.31 | 12.45 | 12.09 | 1.176 | 1.363 |
