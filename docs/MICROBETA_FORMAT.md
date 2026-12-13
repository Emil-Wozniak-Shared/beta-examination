# MicroBeta counter result files (`docs/results/*.txt`, `MBETA.P01`)

These are exports from the Wallac/PerkinElmer MicroBeta software (`C:\mbw\results\`).
The format is plain ASCII with **CRLF** line endings, and fields are **TAB**-separated.

```
C:\mbw\results\A16_244.txt
RUN INFORMATION:
================
Counting protocol no: 16                                  Fri 18-Jan-2019  5:22
Name: COPY_OF_H-3_KORTYZOL_5_MIN
CPM normalization protocol no:  2

*** DETECTORS NOT NORMALIZED          <- or DETECTOR EFFICIENCY / CROSSTALK NORMALIZATION

COLUMNS:
========
 \tSAMPLE\tPOS\tCCPM1\tCCPM1%\t
 \tUnk_1\tA01\t1976\t2.0\t
 ...
PLATES:                                <- optional; redundant 4x6 grid per cassette
=======
Plate 1
Cassette information:
Assay:-/Prot:16/Cass:16/Func:-/Cassette no:   1/Shelf: 1/4*6
...
End of plate 1
Total count rate:   122495.5 CCPM
END
```

## Fields

* **Line 1**: the original path. Its file stem (`A16_244`) is the run ID: protocol 16, run 244.
* **Counting protocol no** + **date/time** (`Fri 18-Jan-2019  5:22`, English month names, day not zero-padded).
* **Name**: the protocol name.
* **COLUMNS table** (one row per tube):
  * col 0: row kind. Blank = measurement, `AVERAGE` / `STDDEV` = replicate summary rows (seen in `A11_000.txt`, `MBETA.P01`). The parser must **skip** them, or use them only for validation.
  * `SAMPLE`: `Unk_n` (unknown), `Background_n`, `Crosstalk_n`, `Normalization_n`. Only `Unk_n` appears in assay files, and *n* is the sequential tube number.
  * `POS`: well position in the cassette (`A01`…`D06` for 24-well, `A01`…`H12` for 96-well). Positions repeat for each cassette, so *n* is the unique key.
  * `CCPM1`: corrected counts per minute. This is **the value the calculation uses**.
  * `CCPM1%`: counting error in %. Store it; it can flag low-count tubes.
  * The header may list more columns in other protocols (CCPM2 …). Parse by header name, not by fixed index.
* **PLATES**: the same CCPM1 values as a grid. Optional; useful for cross-checking.
* `Total count rate`, then `END`.

## Observed variation

* `N01/N02/N16.txt` are **normalization** runs (Background/Crosstalk/Normalization). Not assay data: recognise them and refuse them politely.
* `A16_349.txt` has tab characters after `Name:`. **Its COLUMNS table contains a value (980 cpm,
  tube 7) that is missing from the PLATES grid**, so the file was edited by hand. The parser
  reports `plates_consistent = Some(false)`, and the app shows a warning on the Run tab.
* Tube counts range from 2 to 384, so a run spans several cassettes.
* **The counter reads whole cassettes, including positions without a tube.** Every assay run
  with protocol 16 has a multiple of 24 rows (384, 264, 144, 72, 48). Positions after the
  last real tube read only instrument background: 11–40 cpm with CCPM1% ≥ 25 %, while real
  tubes are under 10 %. Their number varies: A16_244 has 4, A16_358 2, A16_378 6, A16_349 8,
  and A16_343/347/348/414 none. A16_396 is background only (4 cassettes ≈ 30 cpm). An empty
  position can also be inside a run (A16_359, B06 = 27 cpm). See `Assay::mark_empty_tail`.

## From the MicroBeta2 instrument manual

* The rack has 16 shelves, so the maximum is **384 samples with 24-well cassettes**, 1536
  with 96-well and 6144 with 384-well. The cassette type is recognised automatically. The
  header line `…/Shelf: 1/4*6` is the 4 rows × 6 columns format.
* Results are output **in position order A1, A2, A3, …, row by row**, even when 6 or 12
  detectors count in parallel. File order therefore equals plate order.
* `CCPM1` = corrected count rate for isotope 1; `CCPM1%` = theoretical percentage error of CCPM1.
* Correction order: background (`r = i − b`, only if the protocol specifies a background),
  then detector efficiency/crosstalk, then half-life. With background subtraction, an empty
  position reads near 0 instead of ≈ 20 cpm.
* The **plate layout is not fixed**. A16_244 is T,T,Bg,Bg,Bg,Bo,Bo,Bo, 14 standards, 2 unknown/QC, then samples, with 4 blanks at the end. A16_347 starts T, Bg, Bg, Bg, **T**, Bo…. A16_340 has no recognisable T/Bo/standard header (likely a samples-only continuation run that reuses an earlier curve). That means **the layout must be user-assignable**, with templates (see ARCHITECTURE §4).

## Other files in `results/`

* `A16_244.xlsx`, `A16_343.xlsx` (sheet `nr | std | cpm | bind% | Log(dose) | Logit(B-Bg) | error`),
  `A16_244_2021-08-01.xlsx` (`nr | meter read | position | cpm | flagged | filter`, with roles T/NSB/ZERO and a per-tube "flagged" Tak/Nie), and
  `wyniki 20.02.2020.xlsx` (Control/NSB/B0/StandardN grouped by well list).
  These look like exports from **earlier tools**. They're useful as UX references: a per-tube *flagged* state, and a grouped layout of positions per role.
