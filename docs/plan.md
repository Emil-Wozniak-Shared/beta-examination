# Beta Examination

Application should allow to recreate calculation logic inside A16_244.xlsx file.
Application must be in Rust with slint frontend, must run in Linux, Windows, Apple.
Application suppose to be used freely by the scientists

1. Read included files
2. Create TODO list, Architecture, and other important file 
3. Create plan for further steps

## A16_244.xlsx 
Has 2 sheets
- wydruk: describes most important for a scientist information
- Mel8V09: do the calculation

## Mel8V09
Has multiple sections
- Columns A-B and C 7:29: here scientist insert the data from a counter
- calibration curve: block in E13-E37 to J13-J37
- regression: block in L13-M47 to S13-M47
- Other data: E2-E9 to P2-P9

## Notes
- Include everything that is missing in formulas 
- Highlight errors and pass the value further do not allow to break

## Files
- In folder [results](./results) are real results from Microbeta counting device.
- [A16_244.xlsx](./A16_244.xlsx) is a file with calculation with suppose to be reacreated inside an app
