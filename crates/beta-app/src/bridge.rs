//! Conversion of core results / report tables into Slint models.

use std::rc::Rc;

use slint::{Model, ModelRc, SharedString, VecModel};

use beta_core::calc::Results;
use beta_core::diag::max_severity;
use beta_core::{Assay, IssueCode, Lang, Role, Severity};
use beta_io::chart::{self, PointStatus};
use beta_io::export::report::{self, Report, Table};
use beta_io::text::{issues_text, num, sample_value};

use crate::{Cassette, Cell, ChartData, ChartPt, SampleRow, TableData, Tick, Tile, TubeRow};

pub fn sev(s: Option<Severity>) -> i32 {
    match s {
        Some(Severity::Error) => 3,
        Some(Severity::Warning) => 2,
        Some(Severity::Info) => 1,
        None => 0,
    }
}

pub fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(v)))
}

/// Replace the content of `m`, touching only changed rows when the length is unchanged
/// (keeps scroll position and focus in list views).
pub fn update<T: Clone + PartialEq + 'static>(m: &VecModel<T>, rows: Vec<T>) {
    if m.row_count() == rows.len() {
        for (i, r) in rows.into_iter().enumerate() {
            if m.row_data(i).as_ref() != Some(&r) {
                m.set_row_data(i, r);
            }
        }
    } else {
        m.set_vec(rows);
    }
}

fn default_width(header: &str, id: &str, col: usize) -> i32 {
    match (id, col) {
        ("regression" | "ed" | "backfit", 0) => 150,
        ("regression" | "ed" | "backfit", _) => 100,
        ("summary", 0) => 90,
        ("samples", 1) => 80,
        ("samples", 6) => 90,
        ("qc", 0) => 140,
        ("qc", _) => 60,
        ("summary", 6) => 330,
        ("curve", 10) => 420,
        ("samples", 2) => 80,
        ("samples", 3) => 150,
        ("samples", 4) => 110,
        ("samples", 7) => 130,
        ("samples", 10) => 600,
        _ => (header.chars().count() as i32 * 8 + 16).clamp(60, 140),
    }
}

pub fn table(t: &Table) -> TableData {
    let ncol = t
        .rows
        .iter()
        .map(|r| r.len())
        .chain([t.headers.len()])
        .max()
        .unwrap_or(0);
    let widths: Vec<i32> = (0..ncol)
        .map(|i| default_width(t.headers.get(i).map(|s| s.as_str()).unwrap_or(""), t.id, i))
        .collect();
    let rows: Vec<ModelRc<Cell>> = t
        .rows
        .iter()
        .map(|r| {
            model(
                r.iter()
                    .map(|c| Cell {
                        text: c.text.clone().into(),
                        severity: sev(c.severity),
                        num: c.num.is_some(),
                    })
                    .collect(),
            )
        })
        .collect();
    TableData {
        title: t.title.clone().into(),
        headers: model(
            t.headers
                .iter()
                .map(|h| SharedString::from(h.as_str()))
                .collect(),
        ),
        widths: model(widths),
        rows: model(rows),
    }
}

pub fn tube_rows(a: &Assay, r: &Results, lang: Lang) -> Vec<TubeRow> {
    a.tubes
        .iter()
        .map(|t| {
            let tr = r.tube(t.index);
            let issues = tr.map(|x| x.issues.clone()).unwrap_or_default();
            let readout = tr.and_then(|x| x.readout.value);
            TubeRow {
                index: t.index as i32,
                position: t.position.clone().into(),
                role: t.role.index() as i32,
                dose: t.dose.map(fmt_g).unwrap_or_default().into(),
                is_std: t.role == Role::Standard,
                cpm: num(t.cpm, 0).into(),
                err: num(t.count_err_pct, 1).into(),
                pct_b: num(tr.and_then(|x| x.pct_b), 2).into(),
                readout: if readout.is_some() {
                    num(readout, 3)
                } else {
                    String::new()
                }
                .into(),
                excluded: t.is_excluded(),
                reason: t.excluded.clone().unwrap_or_default().into(),
                issues: issues_text(&issues, lang).into(),
                severity: sev(max_severity(&issues)),
            }
        })
        .collect()
}

pub fn fmt_g(v: f64) -> String {
    beta_core::curve::fmt_g(v)
}

pub fn sample_rows(a: &Assay, r: &Results, lang: Lang) -> Vec<SampleRow> {
    r.samples
        .iter()
        .map(|s| {
            let g = &a.samples[s.group];
            let cpm: Vec<String> = s
                .tubes
                .iter()
                .map(|t| num(a.tube(*t).and_then(|x| x.cpm), 0))
                .collect();
            let per: Vec<String> = s
                .tubes
                .iter()
                .map(|t| {
                    let v = num(r.tube(*t).and_then(|x| x.corrected.value), 3);
                    if a.tube(*t).is_some_and(|x| x.is_excluded()) {
                        format!("({v})")
                    } else {
                        v
                    }
                })
                .collect();
            SampleRow {
                group: s.group as i32,
                number: s.number as i32,
                tubes: s
                    .tubes
                    .iter()
                    .map(|t| t.to_string())
                    .collect::<Vec<_>>()
                    .join("/")
                    .into(),
                label: g.label.clone().into(),
                description: g.description.clone().into(),
                remarks: g.remarks.clone().into(),
                dilution: fmt_g(g.dilution).into(),
                cpm: cpm.join(" / ").into(),
                per_tube: per.join(" / ").into(),
                result: sample_value(s, 3).into(),
                result_severity: sev(s.mean.severity()),
                cv: num(s.cv_pct, 1).into(),
                cv_severity: if s.mean.has(IssueCode::HighCv) { 2 } else { 0 },
                issues: issues_text(&s.mean.issues, lang).into(),
            }
        })
        .collect()
}

/// Grid cell of a well position such as `C05` → `(2, 4)`.
fn well(pos: &str) -> Option<(usize, usize)> {
    let pos = pos.trim();
    let mut chars = pos.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    if !letter.is_ascii_uppercase() {
        return None;
    }
    let col: usize = chars.as_str().parse().ok()?;
    let row = (letter as u8 - b'A') as usize;
    Some((row, col.checked_sub(1)?))
}

/// Physical cassette format from the positions used: 4×6, 8×12 or 16×24 wells.
fn cassette_format(a: &Assay) -> (usize, usize) {
    let (mut r, mut c) = (0, 0);
    for t in &a.tubes {
        if let Some((tr, tc)) = well(&t.position) {
            r = r.max(tr);
            c = c.max(tc);
        }
    }
    if r < 4 && c < 6 {
        (4, 6)
    } else if r < 8 && c < 12 {
        (8, 12)
    } else {
        (16, 24)
    }
}

pub fn cassettes(a: &Assay, r: &Results) -> Vec<Cassette> {
    let (rows, cols) = cassette_format(a);
    // A new cassette starts whenever the position sequence restarts (e.g. D06 → A01) or
    // the cassette is full.
    let mut out: Vec<Vec<Tile>> = Vec::new();
    let mut last: Option<usize> = None;
    for t in &a.tubes {
        let cell = well(&t.position).filter(|(r, c)| *r < rows && *c < cols);
        let linear = cell.map(|(r, c)| r * cols + c);
        let restart = match (linear, last) {
            (Some(l), Some(p)) => l <= p,
            _ => false,
        };
        if out.is_empty() || restart || out.last().is_some_and(|c| c.len() >= rows * cols) {
            out.push(Vec::new());
        }
        let Some(cur) = out.last_mut() else { continue };
        // Without a usable position, fill the grid in counting order.
        let (row, col) = cell.unwrap_or((cur.len() / cols, cur.len() % cols));
        last = Some(row * cols + col);
        let issues = r
            .tube(t.index)
            .map(|x| x.issues.clone())
            .unwrap_or_default();
        let s = max_severity(
            &issues
                .into_iter()
                .filter(|i| i.code != IssueCode::Excluded)
                .collect::<Vec<_>>(),
        );
        cur.push(Tile {
            index: t.index as i32,
            position: t.position.clone().into(),
            role: t.role.index() as i32,
            severity: sev(s),
            excluded: t.is_excluded(),
            row: row as i32,
            col: col as i32,
        });
    }
    out.into_iter()
        .enumerate()
        .map(|(i, tiles)| Cassette {
            name: format!("#{}", i + 1).into(),
            rows: rows as i32,
            cols: cols as i32,
            tiles: model(tiles),
        })
        .collect()
}

/// Slint model of a chart from the shared geometry. Path commands are built here, not in
/// Slint, so the UI locale never touches the numbers.
pub fn chart_data(c: &chart::Chart) -> ChartData {
    let ticks = |v: &[chart::Tick]| {
        model(
            v.iter()
                .map(|t| Tick {
                    pos: t.pos as f32,
                    label: t.label.clone().into(),
                })
                .collect(),
        )
    };
    ChartData {
        points: model(
            c.points
                .iter()
                .map(|p| ChartPt {
                    x: p.x as f32,
                    y: p.y as f32,
                    status: match p.status {
                        PointStatus::Used => 0,
                        PointStatus::Dropped => 1,
                        PointStatus::Excluded => 2,
                    },
                    tube: p.tube as i32,
                    info: p.info.clone().into(),
                })
                .collect(),
        ),
        curve: c.curve_commands(10000.0, 10000.0, 0.0, 0.0).into(),
        x_ticks: ticks(&c.x_ticks),
        y_ticks: ticks(&c.y_ticks),
        ref_lines: model(c.ref_lines.iter().map(|y| *y as f32).collect()),
        equation: c.equation.clone().into(),
    }
}

pub fn run_issues(rep: &Report) -> Vec<Cell> {
    rep.run_issues
        .iter()
        .map(|(s, t)| Cell {
            text: t.clone().into(),
            severity: sev(Some(*s)),
            num: false,
        })
        .collect()
}

pub fn report(a: &Assay, r: &Results, lang: Lang) -> Report {
    report::build(a, r, lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wells() {
        assert_eq!(well("A01"), Some((0, 0)));
        assert_eq!(well("D06"), Some((3, 5)));
        assert_eq!(well("h12"), Some((7, 11)));
        assert_eq!(well(""), None);
        assert_eq!(well("A00"), None);
        assert_eq!(well("1A"), None);
    }
}
