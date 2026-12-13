# Beta Examination: user guide / instrukcja

*Polska wersja poniżej.*

## English

### 1. Open a run
**Open run…** (Ctrl+O) opens a MicroBeta result file (`C:\mbw\results\*.txt` or `MBETA.P01`).
The default layout **Kortyzol 24×16** is applied automatically:

| Tubes | Role |
|---|---|
| 1–2 | T (total) |
| 3–5 | NSB (Bg) |
| 6–8 | B0 (Bo) |
| 9–22 | standards 1.25, 2.5, 5, 10, 20, 40, 80 ng/ml in duplicate |
| 23–24 | — unused (shown, never calculated) |
| 25 … | samples in pairs |
| empty positions at the end | ∅ empty (detected automatically, see below) |

**Empty positions.** The counter reads whole cassettes of 4×6 positions (16 cassettes =
384), including positions with no tube. These read only instrument background (about
10–40 cpm). When a layout is applied, the positions at the end of the run that are below
both the NSB mean and the limit in **Settings → Empty cassette position: cpm below**
(default 50) get the role **∅ empty** and are ignored (in A16_244: 381–384). A
low tube *inside* the run is not changed automatically, because a very concentrated
sample also reads below NSB. It gets the warning *Possibly an empty position*, and you
can set its role to ∅ on the **Tubes** tab.

Normalization runs (`N01.txt` …) are recognised and rejected. If the PLATES section of a
file does not match the COLUMNS table (the file was edited by hand), a warning is shown on
the **Run** tab.

### 2. Check the run tab
Fill in the method, analyte, species and assay date.

**Plate layout (profile).** Pick a layout: *Kortyzol 24×16*, *Profil 1* (2 T, 2 NSB,
2 B0, samples ×2), *Profil 2* (3 T, 2 NSB, 2 B0, samples ×3), *Samples only*, or one you
saved. Its form shows the number of T, NSB and B0 tubes, the standard doses (separated by
`;`), the standard replicates, the unused tubes after the standards, and the sample
replicates. The tubes are laid out in that order, and every remaining tube is a sample.
Change the form and press **Apply layout** (this resets roles and doses; exclusions,
labels and dilutions are kept). Type a name and press **Save as profile** to keep it for
later runs. *Profil 1* and *Profil 2* assume the cortisol standards 1.25–80 ng/ml in
duplicate; adjust and save if your series differs.

Changing **Sample replicates** regroups the samples immediately, without touching roles or
doses. Changing the empty-position limit in **Settings** re-detects the empty positions
at the end of the run. The cassette
overview draws every cassette as its 4×6 grid (A–D × 1–6), with each tube coloured by
role. A red frame means an error, an amber frame a warning, and a faded tile an excluded
tube or an empty position.

**Units**: pick the unit of the standards and the unit for results (ng/ml by default).
Converting between mass and molar units (e.g. ng/ml → nmol/l) needs the molar mass in g/mol.

**Standard curve**: for a run without its own standards (e.g. A16_340), press **Use curve
from another run…** and pick the MicroBeta file or saved project of the run that contains
the curve. Its T, NSB, B0 and standards replace this run's own (shown as `R1`, `R2` …). A
project is refused if any of its calibration tubes was excluded, relabelled or had its
value changed. **Own standards** switches back.

### 3. Tubes: roles and exclusions
* Change a tube's role with its drop-down. Change a standard's dose in the *Dose* field
  (confirm with Enter or by leaving the field).
* **Exclude** an outlier with the checkbox and type the reason. The exclusion is stored in
  the project and shown in every report.
* Suspected outliers are marked *Replicate outlier*, using the rule chosen in **Settings**:
  *Diff % from mean* (default, > 20 %), *Dixon Q test 95 %* (groups of 3–10 tubes), or *Off*.
  Nothing is excluded automatically. **Exclude suggested outliers (N)** excludes every
  suggested tube at once with the reason "outlier (suggested)", and each one can be
  re-included afterwards.

### 4. Curve
This tab shows the regression parameters (b, a, r and their SDs), the B80/B50/B20 points,
the back-fit of the standards (c.v., recovery, readout error), the QC checks, the summary
table (mean, N, c.v., %B0, %T, Diff % of every replicate), and the two charts of the
workbook:
* **Calibration curve**: logit(%B) of every standard tube against the dose (log scale), the
  fitted curve and, like Excel's trendline, its equation and R² (for 4-PL the parameters
  A–D). Filled points are used in the fit. A standard that cannot be used (cpm ≥ B0 or ≤ NSB)
  is dropped from the fit and drawn as a red ring; the fit continues with the remaining
  points. Excluded tubes are grey rings.
* **Readout error of the standards**: the deviation (Delta %) of each standard tube's
  back-calculated dose from its nominal dose, by standard point, with a line at 0 %.

Point at a marker to see its tube number and values. **Click a marker to exclude that tube**
(reason "excluded on the chart"); click it again to include it. Everything is recalculated
at once, as when excluding on the Tubes tab.

### 5. Samples
Type the label, description, remarks and dilution for each pair. To set one dilution for
a range of pairs, use **Set dilution for pairs** at the top. The result is the mean of the
dilution-corrected tubes.

How problems are shown (nothing stops the calculation):

| Result | Meaning |
|---|---|
| number | normal result |
| amber number | result with a warning: high c.v., outside the standard range (extrapolated), or one tube invalid |
| `< 1.25 (0.422)` (amber) | below the lowest standard: the bound (× dilution), then the extrapolated value |
| `> 80 (95.1)` (amber) | above the highest standard, shown the same way |
| `< 1.25` / `< LoD` (red) | every tube has cpm ≥ B0, so no number can be read; the concentration is below the curve |
| `> 80` / `> max` (red) | every tube has cpm ≤ NSB, so the concentration is above the curve |
| `—` (red) | no result (no curve, missing cpm …); see *Issues* |

### 6. Report and export
* **Save report (PDF)** writes the report as an A4 PDF file directly: header, QC, curve,
  samples, then the calculation details, with highlighted problems and page numbers.
* **Print report…** (Ctrl+P) opens the report in your web browser, for printing or *Save as PDF*.
* **Export XLSX** (Ctrl+E) writes the sheets *Wydruk/Report* and *Obliczenia/Calculation*, with problem cells highlighted.
* **Export CSV** writes one line per sample at full precision.
* **Save** (Ctrl+S) writes a project file (`.beta.json`). It contains the original counter
  file plus all your edits, and is recalculated whenever it's opened.

### 7. QC history (Levey–Jennings)
The **QC history** tab (or **QC history** on the start screen, without opening a run) follows
the assay from run to run. Each run is stored as one line of values: ED50/ED20/ED80, slope,
|r|, B0/T, NSB/T, Total and B0 cpm, readout error, and the mean of each block of control tubes
(K).
* **Add current run** stores the open run as evaluated, with your layout, exclusions and
  settings. Adding a run again replaces its earlier line.
* **Add files…** evaluates counter files with the first layout and the default settings, or
  projects with their own layout. Runs counted with a different plate layout should be opened,
  laid out, and added with *Add current run*.
* Choose the **analyte** and the **metric**. The chart shows the target mean (green) and ±1, 2
  and 3 SD. Orange points violate the 1-2s warning rule; red points violate a rejection rule
  (1-3s, 2-2s, R-4s, 4-1s, 10x). The rules found are listed next to the chart.
* **Target**: the mean and SD of the first *n* runs (empty = all runs), or a fixed mean and SD,
  e.g. from the kit insert. Press **Apply**.
* **Export CSV** writes the table; **Save report (HTML)** and **Save report (PDF)** write a
  printable page with the chart, the notes and the table.

The history is kept in `qc-history.json` in the configuration folder (see §8), so it survives
restarts and does not need the original files. A run that uses another run's curve keeps only
its control values. The rules are described in `docs/SPREADSHEET_SPEC.md` §10.

### 8. Settings
This tab holds the QC thresholds for the current run. **Apply and save as default**
applies them to the current run and also uses them for new runs. It also holds the outlier
rule, the **standard curve model** and the language switch (Polski/English, plus any added
language; see `docs/TRANSLATING.md`).

**Standard curve model.** The default is the workbook's model (log-logit, least squares),
and results match the workbook. You can switch to a weighted log-logit or a 4-PL
(four-parameter logistic, optionally weighted 1/cpm²) for a run. The results then differ from
the workbook (for 4-PL typically by 3–9 %, see `docs/FIT_STUDY.md`). The Curve tab shows a
notice, and the report names the model. **Apply and save as default** would make it the
default for new runs too; keep the workbook model unless you have a reason.

Saved profiles, and any layout written by hand, are TOML files in the configuration folder
(`~/.config/beta-examination/templates/` on Linux, `%APPDATA%\beta-examination\templates\`
on Windows, `~/Library/Application Support/beta-examination/templates/` on macOS). Use
`crates/beta-io/templates/kortyzol-24x16.toml` as an example. Layouts with a different
block order (e.g. T, NSB, NSB, NSB, T as in A16_347) can only be written by hand.

### Command line
`beta-cli A16_244.txt --exclude 3 --xlsx out.xlsx --pdf out.pdf` prints the full evaluation
and writes exports. Run `beta-cli --help` to see all options. `--history qc.json` also adds the
run to a QC history file.

`beta-cli history runs/*.txt --file qc.json --metric ed50 --baseline 20 --html qc.html` builds
or extends a QC history and prints the Levey–Jennings table with the Westgard rules. Run
`beta-cli history --help` for all options and `--list-metrics` for the metric codes.

---

## Polski

### 1. Otwarcie pomiaru
**Otwórz pomiar…** (Ctrl+O) otwiera plik wyników z licznika MicroBeta (`*.txt`, `MBETA.P01`).
Automatycznie stosowany jest układ **Kortyzol 24×16**: probówki 1–2 T, 3–5 NSB (Bg),
6–8 B0 (Bo), 9–22 wzorce 1,25–80 ng/ml w duplikatach, 23–24 nieużywane (wyświetlane, nie
liczone), dalej próby w parach, a puste pozycje na końcu są oznaczane jako ∅.

**Puste pozycje.** Licznik czyta całe kasety 4×6 (16 kaset = 384 pozycje), także pozycje bez
probówki. Pokazują one tylko tło aparatu (ok. 10–40 cpm). Przy stosowaniu układu pozycje na
końcu pomiaru poniżej średniej NSB i poniżej progu **Ustawienia → Pusta pozycja kasety: cpm
poniżej** (domyślnie 50) dostają rolę **∅ pusta** i są pomijane (w A16_244: 381–384). Niska
probówka *wewnątrz* pomiaru nie jest zmieniana automatycznie, bo bardzo stężona próba też daje
cpm poniżej NSB. Dostaje ostrzeżenie *Prawdopodobnie pusta pozycja* i można ustawić jej rolę ∅
na zakładce **Probówki**.

Pliki normalizacji (`N01.txt` …) są rozpoznawane i odrzucane. Jeśli sekcja PLATES nie zgadza
się z tabelą COLUMNS (plik był edytowany ręcznie), na zakładce **Pomiar** pojawia się
ostrzeżenie.

### 2. Zakładka Pomiar
Uzupełnij metodę, oznaczenie, gatunek i datę oznaczenia.

**Układ płytki (profil).** Wybierz układ: *Kortyzol 24×16*, *Profil 1* (2 T, 2 NSB, 2 B0,
próby ×2), *Profil 2* (3 T, 2 NSB, 2 B0, próby ×3), *Tylko próby* albo własny zapisany.
Formularz pokazuje liczbę probówek T, NSB i B0, dawki wzorców (rozdzielone `;`), powtórzenia
wzorców, nieużywane probówki po wzorcach i powtórzenia prób. Probówki są rozmieszczane w tej
kolejności, a wszystkie pozostałe to próby. Zmień formularz i naciśnij **Zastosuj układ**
(resetuje to role i dawki; wykluczenia, oznaczenia i rozcieńczenia zostają). Wpisz nazwę
i naciśnij **Zapisz jako profil**, aby użyć go przy kolejnych pomiarach. *Profil 1*
i *Profil 2* zakładają wzorce kortyzolu 1,25–80 ng/ml w duplikatach; jeśli seria jest inna,
popraw ją i zapisz.

Zmiana **Powtórzeń prób** od razu przegrupowuje próby, bez zmiany ról i dawek. Zmiana progu
pustej pozycji w **Ustawieniach** ponownie wykrywa puste pozycje na końcu pomiaru. Podgląd kaset
rysuje każdą kasetę jako siatkę 4×6 (A–D × 1–6), z probówkami w kolorze ich roli. Czerwona
ramka oznacza błąd, żółta ramka ostrzeżenie, a wyblakły kafelek probówkę wykluczoną lub
pustą pozycję.

**Jednostki**: wybierz jednostkę wzorców i jednostkę wyników (domyślnie ng/ml). Przeliczenie
między jednostkami masowymi i molowymi (np. ng/ml → nmol/l) wymaga masy molowej w g/mol.

**Krzywa wzorcowa**: dla pomiaru bez własnych wzorców (np. A16_340) naciśnij **Użyj krzywej
z innego pomiaru…** i wskaż plik MicroBeta lub zapisany projekt pomiaru z krzywą. Jego T,
NSB, B0 i wzorce zastępują własne (oznaczone `R1`, `R2` …). Projekt jest odrzucany, jeśli
którąkolwiek probówkę kalibracyjną wykluczono, zmieniono jej rolę/dawkę lub wartość.
**Własne wzorce** przywraca krzywą z bieżącego pomiaru.

### 3. Probówki: role i wykluczenia
* Rolę probówki zmienia się listą rozwijaną. Dawkę wzorca zmienia się w polu *Dawka*
  (zatwierdź Enterem lub wyjściem z pola).
* **Wyklucz** probówkę odstającą zaznaczeniem pola i wpisz powód. Wykluczenie jest zapisywane
  w projekcie i widoczne w raportach.
* Podejrzane probówki są oznaczane jako *Odstające powtórzenie* według reguły wybranej
  w **Ustawieniach**: *Diff % od średniej* (domyślnie, > 20 %), *test Q Dixona 95 %* (grupy
  3–10 probówek) lub *Wyłączone*. Program niczego nie wyklucza sam. Przycisk **Wyklucz
  sugerowane odstające (N)** wyklucza wszystkie sugerowane probówki naraz z powodem „outlier
  (suggested)”. Każdą można potem przywrócić.

### 4. Krzywa
Zakładka pokazuje parametry regresji (b, a, r i ich SD), punkty B80/B50/B20, odczyt wzorców
(c.v., odzysk, błąd odczytu), kontrolę jakości, podsumowanie grup (średnia, N, c.v., %B0,
%T, Diff % każdego powtórzenia) oraz oba wykresy z arkusza:
* **Krzywa wzorcowa**: logit(%B) każdej probówki wzorca względem dawki (skala log.),
  dopasowana krzywa oraz, jak linia trendu w Excelu, jej równanie i R² (dla 4-PL parametry
  A–D). Pełne punkty są użyte w dopasowaniu. Wzorzec, którego nie da się użyć (cpm ≥ B0 lub
  ≤ NSB), jest pomijany i rysowany jako czerwone kółko; regresja liczona jest dalej
  z pozostałych punktów. Probówki wykluczone to szare kółka.
* **Błąd odczytu krzywej kalibracyjnej**: odchylenie (Delta %) odczytanej dawki każdej
  probówki wzorca od dawki nominalnej, dla kolejnych punktów krzywej, z linią 0 %.

Wskaż punkt myszą, aby zobaczyć numer probówki i wartości. **Kliknięcie punktu wyklucza tę
probówkę** (powód „wykluczona na wykresie”); ponowne kliknięcie ją przywraca. Wszystko
przelicza się od razu, jak przy wykluczaniu w zakładce Probówki.

### 5. Próby
Dla każdej pary wpisz oznaczenie, opis, uwagi i rozcieńczenie. Aby ustawić jedno
rozcieńczenie dla zakresu par, użyj pola **Ustaw rozcieńczenie dla par**. Wynik to średnia
z probówek przeliczonych przez rozcieńczenie.

Oznaczenia problemów (obliczenia nigdy się nie zatrzymują):
* **liczba**: wynik prawidłowy.
* **żółta liczba**: wynik z ostrzeżeniem (wysokie c.v., poza zakresem wzorców, jedna probówka błędna).
* **`< 1,25 (0,422)`** (żółte): poniżej najniższego wzorca. Najpierw granica (× rozcieńczenie), potem wartość ekstrapolowana.
* **`> 80 (95,1)`** (żółte): powyżej najwyższego wzorca, zapis analogiczny.
* **`< 1,25` / `< LoD`** (czerwone): wszystkie probówki mają cpm ≥ B0, więc nie da się odczytać liczby; stężenie jest poniżej krzywej.
* **`> 80` / `> max`** (czerwone): wszystkie probówki mają cpm ≤ NSB, więc stężenie jest powyżej krzywej.
* **`—`** (czerwone): brak wyniku (brak krzywej, brak cpm …); przyczyna jest w kolumnie *Problemy*.

### 6. Raport i eksport
* **Zapisz raport (PDF)** od razu zapisuje raport jako plik PDF (A4): nagłówek, QC, krzywa,
  próby, a potem szczegóły obliczeń, z podświetlonymi problemami i numerami stron.
* **Drukuj raport…** (Ctrl+P) otwiera raport w przeglądarce, do druku lub *Zapisz jako PDF*.
* **Eksport XLSX** (Ctrl+E) zapisuje arkusze *Wydruk* i *Obliczenia* z podświetlonymi problemami.
* **Eksport CSV** zapisuje jedną linię na próbę, z pełną precyzją.
* **Zapisz** (Ctrl+S) tworzy plik projektu `.beta.json`. Zawiera on oryginalny plik
  z licznika i wszystkie zmiany, a przy każdym otwarciu jest przeliczany na nowo.

### 7. Historia QC (Levey–Jennings)
Zakładka **Historia QC** (albo przycisk **Historia QC** na ekranie startowym, bez otwierania
pomiaru) śledzi oznaczenie z pomiaru na pomiar. Każdy pomiar zapisywany jest jako jeden wiersz
wartości: ED50/ED20/ED80, nachylenie, |r|, B0/T, NSB/T, średnie cpm Total i B0, błąd odczytu
oraz średnia każdego bloku probówek kontrolnych (K).
* **Dodaj bieżący pomiar** zapisuje otwarty pomiar tak, jak jest przeliczony (z układem,
  wykluczeniami i ustawieniami). Ponowne dodanie pomiaru zastępuje jego poprzedni wiersz.
* **Dodaj pliki…** przelicza pliki z licznika pierwszym układem i domyślnymi ustawieniami,
  a projekty z ich własnym układem. Pomiary z innym układem płytki otwórz, ustaw układ i dodaj
  przyciskiem *Dodaj bieżący pomiar*.
* Wybierz **oznaczenie** i **parametr**. Wykres pokazuje średnią docelową (zielona) i ±1, 2
  i 3 SD. Pomarańczowe punkty łamią regułę ostrzegawczą 1-2s, czerwone regułę odrzucenia (1-3s,
  2-2s, R-4s, 4-1s, 10x). Znalezione reguły są wypisane obok wykresu.
* **Cel**: średnia i SD pierwszych *n* pomiarów (puste = wszystkie) albo stała średnia i SD,
  np. z ulotki zestawu. Naciśnij **Zastosuj**.
* **Eksport CSV** zapisuje tabelę; **Zapisz raport (HTML)** i **Zapisz raport (PDF)** zapisują
  stronę do druku z wykresem, uwagami i tabelą.

Historia jest zapisana w pliku `qc-history.json` w folderze konfiguracji, więc przetrwa
ponowne uruchomienie i nie wymaga oryginalnych plików. Pomiar korzystający z krzywej innego
pomiaru zachowuje tylko wartości kontroli. Reguły opisuje `docs/SPREADSHEET_SPEC.md` §10.

### 8. Ustawienia
Zakładka zawiera progi kontroli jakości dla bieżącego pomiaru. **Zastosuj i zapisz jako
domyślne** stosuje je do bieżącego pomiaru i używa również dla nowych pomiarów. Tu też
znajduje się reguła wykrywania probówek odstających, **model krzywej wzorcowej** i przełącznik języka (można dodać
własny język, patrz `docs/TRANSLATING.md`). Zapisane profile i układy pisane ręcznie to pliki TOML w folderze
konfiguracji (`…/beta-examination/templates/`).

**Model krzywej wzorcowej.** Domyślny jest model z arkusza (log-logit, najmniejsze kwadraty)
i wyniki zgadzają się z arkuszem. Dla pomiaru można wybrać log-logit ważony albo 4-PL
(logistyczny 4-parametrowy, opcjonalnie ważony 1/cpm²). Wyniki różnią się wtedy od arkusza
(dla 4-PL zwykle o 3–9 %, zob. `docs/FIT_STUDY.md`). Zakładka Krzywa pokazuje informację,
a raport podaje użyty model. Pozostaw model z arkusza, jeśli nie ma powodu do zmiany. Wzorem jest plik
`crates/beta-io/templates/kortyzol-24x16.toml`.
