# Open questions for the scientists or owner

Answers change defaults, not the architecture. The behaviour in **bold** is what is
implemented now (after the answers below). All questions are answered.

1. **Tubes 23–24** in A16_244 (512, 536 cpm, which is above B0) aren't used by the sheet. Are they a control or reference sample ("KK" in `G12`)? **Decided: `Unused`, shown but not calculated.**
2. **Last 4 tubes** (381–384, ~17 cpm): are these trailing Bg/blank tubes? Should they be averaged into NSB? **Decided: they are empty cassette positions (the counter reads whole 4×6 cassettes). They are detected by cpm and get role `Empty` (∅); their number varies per run.**
3. **Outlier rule**: tube 3 (49 cpm vs 32/36) was dropped by hand. Should the app *suggest* exclusions (e.g. Diff% > 20 %, or Dixon/Grubbs), or keep exclusion purely manual? **Decided: selectable rule (off / Diff % / Dixon Q95) with suggestions and an "exclude suggested" button.**
4. **QC acceptance thresholds**: minimum |r|, maximum pair CV%, NSB/T, B0/T, and maximum recovery error. **Decided: these defaults are applied: |r| ≥ 0.98, CV ≤ 15 %, NSB/T ≤ 5 %, B0/T 15–60 %, recovery error ≤ 20 %.**
5. **Out-of-range samples** (cpm ≥ B0 or ≤ NSB): report "< LoD" / "> max", or a numeric extrapolation? **Decided: text marker with the number, e.g. `< 1.25 (0.422)`.**
6. **Pair with one invalid tube**: report the remaining tube's value (warning), or no result? **Decided: remaining tube, with a warning; tubes can still be excluded.**
7. **Units**: ng/ml everywhere? (`O24` says pg.) Do other analytes (e.g. testosterone, see `N16.txt`) need different standard series or units? **Decided: selectable standards and result unit, ng/ml by default; standard series per template.**
8. Columns **AG/AH ("p3", "p2")** and **Wydruk `K` = 1** flags: what are they for? **Decided: ignored (user scratch data).**
9. Is there a **weighted fit** or 4-PL fit requirement, or is log-logit OLS (as in the sheet) enough? **Decided: log-logit OLS as in the workbook by default; weighted log-logit and 4-PL selectable.**
10. **Licence**: GPLv3 for the whole app, or MIT/Apache with Slint's royalty-free licence (attribution shown in the About dialog)? **Decided: MIT OR Apache-2.0, Slint royalty-free.**
11. **UI language**: Polish, English, or both? **Decided: Polish by default, English, plus user-added languages via `.po` files.**
12. Should **samples-only runs** (e.g. A16_340) reuse a curve from an earlier run? **Decided: yes, if the source's calibration tubes are unchanged.**

## Answers
1. marked as unused
2. marked as unused
3. give option for that and suggest
4. apply
5. text marker with number
6. remaining tubes with warning (possible to exclude)
7. give options for units pair with default ng/ml
8. ignore they are user garbage
9. not sure, add task I figure it out
10. follow libraries but as open as possible
11. Polish default, add english as possible, also if possible allow to add language 
12. Reuse if nothing in it changed (not excluded, changed label, changed value)

## How the answers were implemented

| # | Implemented as |
|---|---|
| 1 | Template `kortyzol-24x16`: tubes 23–24 get role `Unused` (shown, never used in any calculation). |
| 2 | Refined by the follow-up "some tubes are not filled, but the device has fixed 6×4 plates": positions at the end of the run below both the NSB mean and *Settings → Empty cassette position: cpm below* (default 50) get role `Empty` (∅) when a layout is applied. A16_244 has 4 (381–384), A16_358 2, A16_378 6, A16_343 0. Low tubes inside a run keep their role and get a `PossiblyEmpty` warning. |
| 3 | Settings → *Outlier suggestions*: Off / Diff % from mean (default) / Dixon Q 95 % (3–10 tubes). Suggestions appear as a `ReplicateOutlier` warning, and Tubes → *Exclude suggested outliers (N)* excludes them in one click (reason "outlier (suggested)"). CLI: `--outlier-rule off\|diff\|dixon`. |
| 4 | The defaults are applied: \|r\| ≥ 0.98, CV ≤ 15 %, NSB/T ≤ 5 %, B0/T 15–60 %, readout error ≤ 20 %. |
| 5 | Out-of-range samples show a marker plus the bound and the extrapolated number, e.g. `< 1.25 (0.422)` or `> 80 (95.1)`. If no number can be computed, the result is `< LoD` / `> max`. |
| 6 | Unchanged: the remaining tube is reported with a warning. Every tube can still be excluded on the Tubes tab. |
| 7 | Run tab → *Units*: standards unit and result unit (13 units, ng/ml default). Converting between mass and molar units needs a molar mass. CLI: `--unit`, `--result-unit`, `--molar-mass`. |
| 8 | Ignored. |
| 9 | Decided: "keep what was in the sample xlsx, that is the priority, you may allow user to switch to different model". Log-logit OLS stays the default; weighted log-logit, 4-PL and weighted 4-PL can be chosen in Settings (CLI `--model`). A non-default model shows an Info notice, and the report names the model. Spec: SPREADSHEET_SPEC.md §9; data: FIT_STUDY.md. |
| 10 | App licence: MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE). Slint is used under its Royalty-free 2.0 licence (AboutSlint attribution). Dependency notes are in NOTICE.md. |
| 11 | Polish by default, English selectable. New languages can be added as `lang/<code>/LC_MESSAGES/beta-app.po` and appear in the selector and in `beta-cli --lang` automatically (docs/TRANSLATING.md). The same catalogue also translates texts generated in Rust (issues, report labels, exports). |
| 12 | Run tab → *Standard curve → Use curve from another run…* accepts a MicroBeta file or a project. A project is refused if any calibration tube in it was excluded, relabelled (role/dose) or had its value changed. |
