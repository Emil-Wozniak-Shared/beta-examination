//! `beta-cli`: evaluate a MicroBeta run (or a saved project) from the command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use beta_core::trend::{Metric, Target};
use beta_core::{Assay, Lang, OutlierRule, Severity, run};
use beta_io::export::report::{Report, Table};
use beta_io::export::{csv, html, pdf, report, xlsx};
use beta_io::history::{Entry, History, entry_from_file};
use beta_io::{Layout, Project, chart, import_run, layout};

const USAGE: &str = "\
Usage: beta-cli <run.txt | project.beta.json> [options]
       beta-cli history [runs or projects…] [history options]   (see beta-cli history --help)

Options:
  --layout <name|file.toml>  layout template (default: first built-in, \"Kortyzol 24×16\")
  --exclude <n,n,...>        exclude tubes by number (reason: \"cli\")
  --lang <code>              output language: pl (default), en, or any code in lang/
  --tubes                    also print the per-tube table
  --xlsx <file>              write XLSX export
  --csv <file>               write samples CSV
  --html <file>              write printable HTML report
  --pdf <file>               write the report as PDF
  --save <file>              save as project (.beta.json)
  --reference <file>         use the curve of another run (.txt) or unmodified project (.json)
  --unit <unit>              unit of the standards (default ng/ml)
  --result-unit <unit>       unit of sample results (e.g. pg/ml, nmol/l)
  --molar-mass <g/mol>       molar mass for mol units (cortisol: 362.46)
  --outlier-rule <r>         off | diff | dixon (default diff)
  --model <m>                curve model: ols (workbook, default) | wls | 4pl | 4pl-w
  --history <file.json>      add this run to a QC history file (created if missing)
  --list-layouts             list built-in layouts and exit
";

struct Args {
    input: PathBuf,
    layout: Option<String>,
    exclude: Vec<u32>,
    lang: Lang,
    tubes: bool,
    xlsx: Option<PathBuf>,
    csv: Option<PathBuf>,
    html: Option<PathBuf>,
    pdf: Option<PathBuf>,
    save: Option<PathBuf>,
    reference: Option<PathBuf>,
    unit: Option<String>,
    result_unit: Option<String>,
    molar_mass: Option<f64>,
    outlier_rule: Option<OutlierRule>,
    model: Option<beta_core::CurveModel>,
    history: Option<PathBuf>,
}

fn parse_lang(code: &str) -> Result<Lang, String> {
    let lang = Lang::from_code(code);
    if lang == Lang::EN && !code.eq_ignore_ascii_case("en") {
        let known: Vec<&str> = Lang::available().iter().map(|l| l.0).collect();
        return Err(format!(
            "unknown language '{code}' (available: {})",
            known.join(", ")
        ));
    }
    Ok(lang)
}

fn parse_args() -> Result<Option<Args>, String> {
    let mut it = std::env::args().skip(1);
    let mut input = None;
    let mut a = Args {
        input: PathBuf::new(),
        layout: None,
        exclude: vec![],
        lang: Lang::PL,
        tubes: false,
        xlsx: None,
        csv: None,
        html: None,
        pdf: None,
        save: None,
        reference: None,
        unit: None,
        result_unit: None,
        molar_mass: None,
        outlier_rule: None,
        model: None,
        history: None,
    };
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(None);
            }
            "--list-layouts" => {
                for l in layout::builtin() {
                    println!("{}", l.name);
                }
                return Ok(None);
            }
            "--layout" => a.layout = Some(val("--layout")?),
            "--exclude" => {
                for n in val("--exclude")?.split(',') {
                    a.exclude.push(
                        n.trim()
                            .parse()
                            .map_err(|_| format!("bad tube number '{n}'"))?,
                    );
                }
            }
            "--lang" => a.lang = parse_lang(&val("--lang")?)?,
            "--tubes" => a.tubes = true,
            "--history" => a.history = Some(val("--history")?.into()),
            "--xlsx" => a.xlsx = Some(val("--xlsx")?.into()),
            "--csv" => a.csv = Some(val("--csv")?.into()),
            "--html" => a.html = Some(val("--html")?.into()),
            "--pdf" => a.pdf = Some(val("--pdf")?.into()),
            "--save" => a.save = Some(val("--save")?.into()),
            "--reference" => a.reference = Some(val("--reference")?.into()),
            "--unit" => a.unit = Some(val("--unit")?),
            "--result-unit" => a.result_unit = Some(val("--result-unit")?),
            "--molar-mass" => {
                let v = val("--molar-mass")?;
                a.molar_mass = Some(v.parse().map_err(|_| format!("bad molar mass '{v}'"))?);
            }
            "--outlier-rule" => {
                a.outlier_rule = Some(match val("--outlier-rule")?.as_str() {
                    "off" => OutlierRule::Off,
                    "diff" => OutlierRule::DiffPct,
                    "dixon" => OutlierRule::DixonQ,
                    o => return Err(format!("unknown outlier rule '{o}'")),
                })
            }
            "--model" => {
                let v = val("--model")?;
                a.model = Some(
                    beta_core::CurveModel::parse(&v)
                        .ok_or_else(|| format!("unknown model '{v}' (ols | wls | 4pl | 4pl-w)"))?,
                );
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => input = Some(PathBuf::from(s)),
        }
    }
    a.input = input.ok_or("missing input file")?;
    Ok(Some(a))
}

fn find_layout(spec: &Option<String>) -> Result<Layout, String> {
    let builtin = layout::builtin();
    match spec {
        None => builtin
            .into_iter()
            .next()
            .ok_or("no built-in layout".into()),
        Some(s) if Path::new(s).exists() => {
            let text = std::fs::read_to_string(s).map_err(|e| e.to_string())?;
            Layout::from_toml(&text).map_err(|e| e.to_string())
        }
        Some(s) => builtin
            .into_iter()
            .find(|l| l.name.to_lowercase().contains(&s.to_lowercase()))
            .ok_or(format!("layout '{s}' not found (use --list-layouts)")),
    }
}

fn load(args: &Args) -> Result<(Assay, Project), String> {
    let is_project = args.input.to_string_lossy().ends_with(".json");
    if is_project {
        let p = Project::load(&args.input).map_err(|e| e.to_string())?;
        let mut a = p.assay.clone();
        if args.layout.is_some() {
            find_layout(&args.layout)?.apply(&mut a);
        }
        Ok((a, p))
    } else {
        let (rf, raw) = import_run(&args.input).map_err(|e| e.to_string())?;
        if rf.plates_consistent == Some(false) {
            eprintln!("warning: PLATES section differs from COLUMNS table (file edited?)");
        }
        let mut a = rf.to_assay();
        find_layout(&args.layout)?.apply(&mut a);
        let name = args
            .input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let p = Project::new(name, raw, a.clone());
        Ok((a, p))
    }
}

fn mark(s: Option<Severity>) -> &'static str {
    match s {
        Some(Severity::Error) => "!!",
        Some(Severity::Warning) => "! ",
        Some(Severity::Info) => "i ",
        None => "  ",
    }
}

fn print_table(t: &Table) {
    println!("\n== {} ==", t.title);
    let ncol = t
        .rows
        .iter()
        .map(|r| r.len())
        .chain([t.headers.len()])
        .max()
        .unwrap_or(0);
    let mut w = vec![0usize; ncol];
    for (i, h) in t.headers.iter().enumerate() {
        w[i] = w[i].max(h.chars().count());
    }
    for r in &t.rows {
        for (i, c) in r.iter().enumerate() {
            w[i] = w[i].max(c.text.chars().count().min(70));
        }
    }
    if !t.headers.is_empty() {
        let h: Vec<String> = t
            .headers
            .iter()
            .enumerate()
            .map(|(i, h)| format!("{:<1$}", h, w[i]))
            .collect();
        println!("   {}", h.join(" | "));
    }
    for r in &t.rows {
        let sev = r.iter().filter_map(|c| c.severity).max();
        let cells: Vec<String> = r
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let txt: String = c.text.chars().take(70).collect();
                if c.num.is_some() {
                    format!("{:>1$}", txt, w[i])
                } else {
                    format!("{:<1$}", txt, w[i])
                }
            })
            .collect();
        println!("{} {}", mark(sev), cells.join(" | "));
    }
}

fn print_report(rep: &Report, tubes: bool) {
    println!("{}", rep.title);
    for (k, v) in &rep.meta {
        if !v.is_empty() {
            println!("  {k}: {v}");
        }
    }
    for (s, txt) in &rep.run_issues {
        println!("{} {txt}", mark(Some(*s)));
    }
    for t in &rep.head {
        print_table(t);
    }
    for t in &rep.detail {
        if t.id != "tubes" || tubes {
            print_table(t);
        }
    }
    print_table(&rep.samples);
}

fn real_main() -> Result<(), String> {
    let Some(args) = parse_args()? else {
        return Ok(());
    };
    let (mut assay, mut project) = load(&args)?;
    if let Some(u) = &args.unit {
        assay.meta.unit = u.clone();
    }
    if let Some(u) = &args.result_unit {
        assay.meta.result_unit = u.clone();
    }
    if args.molar_mass.is_some() {
        assay.meta.molar_mass = args.molar_mass;
    }
    if let Some(r) = args.outlier_rule {
        assay.settings.outlier_rule = r;
    }
    if let Some(m) = args.model {
        assay.settings.curve_model = m;
    }
    if let Some(p) = &args.reference {
        let layouts = layout::builtin();
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let curve = if name.ends_with(".json") {
            let proj = Project::load(p).map_err(|e| e.to_string())?;
            beta_io::reference::from_project(&proj, &layouts)
        } else {
            let text = std::fs::read(p).map_err(|e| e.to_string())?;
            beta_io::reference::from_run(&String::from_utf8_lossy(&text), &name, &layouts[0])
        }
        .map_err(|e| e.to_string())?;
        assay.reference = Some(curve);
    }
    for n in &args.exclude {
        match assay.tube_mut(*n) {
            Some(t) => t.excluded = Some("cli".into()),
            None => eprintln!("warning: tube {n} not found"),
        }
    }
    let results = run(&assay);
    let rep = report::build(&assay, &results, args.lang);
    print_report(&rep, args.tubes);

    if let Some(p) = &args.xlsx {
        xlsx::save(&rep, p).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &args.csv {
        std::fs::write(p, csv::table_to_csv(&rep.samples)).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &args.html {
        std::fs::write(p, html::render(&rep, &chart::build(&results), args.lang))
            .map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &args.pdf {
        pdf::save(&rep, &chart::build(&results), args.lang, p).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &args.history {
        let mut h = History::load(p).map_err(|e| e.to_string())?;
        let mut e = Entry::from_run(&assay, &results);
        e.source = project.source_file_name.clone();
        let replaced = h.upsert(e);
        h.save(p).map_err(|e| e.to_string())?;
        eprintln!(
            "{} {} in {}",
            if replaced { "updated" } else { "added" },
            assay.meta.run_id,
            p.display()
        );
    }
    if let Some(p) = &args.save {
        project.assay = assay;
        project.save(p).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    Ok(())
}

const HISTORY_USAGE: &str = "\
Usage: beta-cli history [runs or projects…] [options]

Levey–Jennings QC history with Westgard rules. Counter files are evaluated with the layout
(default: first built-in); projects use their own layout and settings.

Options:
  --file <history.json>      read this history; added runs and the target are saved to it
  --layout <name|file.toml>  layout for counter files
  --model <m>                curve model for counter files: ols | wls | 4pl | 4pl-w
  --metric <code>            metric to chart (default ed50; see --list-metrics)
  --analyte <name>           only runs of this analyte
  --baseline <n>             target = mean and SD of the first n runs (0 = all)
  --target <mean,sd>         fixed target instead of a baseline
  --remove <run id>          remove a run from the history
  --lang <code>              output language: pl (default), en, …
  --csv <file>               write the table as CSV
  --html <file>              write a printable HTML page with the chart
  --pdf <file>               write the chart, notes and table as PDF (A4 landscape)
  --list-metrics             list the metrics available in the history and exit
";

fn history_main(args: Vec<String>) -> Result<(), String> {
    let mut it = args.into_iter();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut file: Option<PathBuf> = None;
    let mut layout_spec: Option<String> = None;
    let mut model: Option<beta_core::CurveModel> = None;
    let mut metric = Metric::Ed50;
    let mut analyte: Option<String> = None;
    let mut target: Option<Target> = None;
    let mut remove: Vec<String> = Vec::new();
    let mut lang = Lang::PL;
    let mut csv_out: Option<PathBuf> = None;
    let mut html_out: Option<PathBuf> = None;
    let mut pdf_out: Option<PathBuf> = None;
    let mut list = false;
    while let Some(arg) = it.next() {
        let mut val = |name: &str| it.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HISTORY_USAGE}");
                return Ok(());
            }
            "--file" => file = Some(val("--file")?.into()),
            "--layout" => layout_spec = Some(val("--layout")?),
            "--model" => {
                let v = val("--model")?;
                model = Some(
                    beta_core::CurveModel::parse(&v)
                        .ok_or_else(|| format!("unknown model '{v}' (ols | wls | 4pl | 4pl-w)"))?,
                );
            }
            "--metric" => {
                let v = val("--metric")?;
                metric = Metric::parse(&v)
                    .ok_or_else(|| format!("unknown metric '{v}' (see --list-metrics)"))?;
            }
            "--analyte" => analyte = Some(val("--analyte")?),
            "--baseline" => {
                let v = val("--baseline")?;
                target = Some(Target::Baseline(
                    v.parse().map_err(|_| format!("bad number of runs '{v}'"))?,
                ));
            }
            "--target" => {
                let v = val("--target")?;
                let (m, sd) = v
                    .split_once(',')
                    .and_then(|(m, sd)| Some((m.trim().parse().ok()?, sd.trim().parse().ok()?)))
                    .filter(|(_, sd): &(f64, f64)| *sd > 0.0)
                    .ok_or_else(|| format!("bad target '{v}' (expected mean,sd with sd > 0)"))?;
                target = Some(Target::Fixed { mean: m, sd });
            }
            "--remove" => remove.push(val("--remove")?),
            "--lang" => lang = parse_lang(&val("--lang")?)?,
            "--csv" => csv_out = Some(val("--csv")?.into()),
            "--html" => html_out = Some(val("--html")?.into()),
            "--pdf" => pdf_out = Some(val("--pdf")?.into()),
            "--list-metrics" => list = true,
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            s => files.push(PathBuf::from(s)),
        }
    }
    let mut h = match &file {
        Some(p) => History::load(p).map_err(|e| e.to_string())?,
        None => History::default(),
    };
    let layout = find_layout(&layout_spec)?;
    let mut settings = beta_core::Settings::default();
    if let Some(m) = model {
        settings.curve_model = m;
    }
    for p in &files {
        match entry_from_file(p, &layout, &settings) {
            Ok(e) => {
                h.upsert(e);
            }
            Err(e) => eprintln!("skipped {}: {e}", p.display()),
        }
    }
    for id in &remove {
        let before = h.entries.len();
        h.entries.retain(|e| &e.run_id != id);
        if h.entries.len() == before {
            eprintln!("warning: run {id} not in the history");
        }
    }
    if let Some(t) = target {
        h.target = t;
    }
    if let Some(p) = &file {
        h.save(p).map_err(|e| e.to_string())?;
    }
    let analyte = analyte.as_deref();
    if list {
        for m in h.metrics(analyte) {
            println!("{:<14} {}", m.code(), m.name(lang));
        }
        return Ok(());
    }
    if h.select(analyte).is_empty() {
        return Err("no runs in the history (add counter files or projects)".into());
    }
    for (s, text) in h.notes(metric, analyte, lang) {
        println!("{} {text}", mark(s));
    }
    print_table(&h.table(metric, analyte, lang));
    if let Some(p) = &csv_out {
        std::fs::write(p, csv::table_to_csv(&h.table(metric, analyte, lang)))
            .map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &html_out {
        std::fs::write(p, h.to_html(metric, analyte, lang)).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    if let Some(p) = &pdf_out {
        let bytes = h.to_pdf(metric, analyte, lang).map_err(|e| e.to_string())?;
        std::fs::write(p, bytes).map_err(|e| e.to_string())?;
        eprintln!("written {}", p.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (res, usage) = if args.first().is_some_and(|a| a == "history") {
        (history_main(args[1..].to_vec()), HISTORY_USAGE)
    } else {
        (real_main(), USAGE)
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}\n\n{usage}");
            ExitCode::FAILURE
        }
    }
}
