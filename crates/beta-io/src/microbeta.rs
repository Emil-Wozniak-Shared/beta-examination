//! Parser for MicroBeta result files (`docs/MICROBETA_FORMAT.md`).

use std::collections::BTreeMap;

use beta_core::{Assay, AssayMeta, Role, Tube};

use crate::error::IoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    Measurement,
    Average,
    StdDev,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub sample: String,
    /// Tube number from `Unk_n` (sequential fallback).
    pub index: u32,
    pub position: String,
    /// All numeric columns by header name (CCPM1, CCPM1%, …).
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunFile {
    /// First line: original path on the counter PC.
    pub source_path: String,
    /// File stem, e.g. `A16_244`.
    pub run_id: String,
    pub protocol_no: Option<u32>,
    pub protocol_name: String,
    /// ISO `YYYY-MM-DD HH:MM` if parseable, else the raw text.
    pub counted_at: String,
    /// Line starting with `***`, e.g. `DETECTORS NOT NORMALIZED`.
    pub normalization: String,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
    /// `AVERAGE`/`STDDEV` summary rows that were skipped.
    pub skipped_summary_rows: usize,
    pub total_count_rate: Option<f64>,
    /// `Some(true)` if the PLATES grids agree with the COLUMNS table.
    pub plates_consistent: Option<bool>,
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// `Fri 18-Jan-2019  5:22` → `2019-01-18 05:22` (searches anywhere in the line).
pub fn parse_timestamp(line: &str) -> Option<String> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let parts: Vec<&str> = tok.split('-').collect();
        if parts.len() != 3 {
            continue;
        }
        let (Ok(d), Some(m), Ok(y)) = (
            parts[0].parse::<u32>(),
            MONTHS.iter().position(|m| parts[1].eq_ignore_ascii_case(m)),
            parts[2].parse::<u32>(),
        ) else {
            continue;
        };
        let mut out = format!("{y:04}-{:02}-{d:02}", m + 1);
        if let Some(t) = tokens.get(i + 1)
            && let Some((h, mi)) = t.split_once(':')
            && let (Ok(h), Ok(mi)) = (h.parse::<u32>(), mi.parse::<u32>())
        {
            out.push_str(&format!(" {h:02}:{mi:02}"));
        }
        return Some(out);
    }
    None
}

fn parse_num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    s.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn index_from_sample(name: &str) -> Option<u32> {
    name.rsplit_once('_')
        .and_then(|(_, n)| n.trim().parse().ok())
}

/// Parse the text of a result file. `file_name` is used for the run id.
pub fn parse(text: &str, file_name: &str) -> Result<RunFile, IoError> {
    let lines: Vec<&str> = text.lines().map(|l| l.trim_end_matches('\r')).collect();
    if lines.iter().all(|l| l.trim().is_empty()) {
        return Err(IoError::Format("empty file".into()));
    }
    let stem = std::path::Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut rf = RunFile {
        run_id: stem,
        ..Default::default()
    };
    rf.source_path = lines
        .first()
        .map(|l| l.trim().to_string())
        .unwrap_or_default();

    let mut i = 0;
    let mut header_idx = None;
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        if let Some(rest) = t.strip_prefix("Counting protocol no:").or_else(|| {
            t.strip_prefix("CPM normalization protocol no:")
                .filter(|_| rf.protocol_no.is_none())
        }) {
            rf.protocol_no = rest.split_whitespace().next().and_then(|n| n.parse().ok());
            if let Some(ts) = parse_timestamp(rest) {
                rf.counted_at = ts;
            }
        } else if let Some(rest) = t.strip_prefix("Name:") {
            rf.protocol_name = rest.trim().to_string();
        } else if let Some(rest) = t.strip_prefix("***") {
            rf.normalization = rest.trim().to_string();
        } else if t == "COLUMNS:" {
            // Skip "========" and take the next non-empty line as header.
            let mut j = i + 1;
            while j < lines.len()
                && (lines[j].trim().is_empty() || lines[j].trim().starts_with('='))
            {
                j += 1;
            }
            header_idx = Some(j);
            break;
        }
        i += 1;
    }
    let Some(h) = header_idx.filter(|h| *h < lines.len()) else {
        return Err(IoError::Format("no COLUMNS table found".into()));
    };
    let header: Vec<String> = lines[h].split('\t').map(|s| s.trim().to_string()).collect();
    let col = |name: &str| header.iter().position(|c| c.eq_ignore_ascii_case(name));
    let (Some(c_sample), Some(c_pos)) = (col("SAMPLE"), col("POS")) else {
        return Err(IoError::Format("COLUMNS header lacks SAMPLE/POS".into()));
    };
    if col("CCPM1").is_none() {
        return Err(IoError::Format("COLUMNS header lacks CCPM1".into()));
    }
    rf.columns = header.iter().filter(|c| !c.is_empty()).cloned().collect();

    let mut seq = 0u32;
    let mut k = h + 1;
    while k < lines.len() {
        let l = lines[k];
        let t = l.trim();
        if t.is_empty() || t == "PLATES:" || t == "END" || t.starts_with("Total count rate") {
            break;
        }
        let f: Vec<&str> = l.split('\t').collect();
        let kind = match f.first().map(|s| s.trim().to_ascii_uppercase()) {
            Some(s) if s.is_empty() => RowKind::Measurement,
            Some(s) if s == "AVERAGE" => RowKind::Average,
            Some(s) if s == "STDDEV" => RowKind::StdDev,
            _ => RowKind::Measurement,
        };
        k += 1;
        if kind != RowKind::Measurement {
            rf.skipped_summary_rows += 1;
            continue;
        }
        let sample = f
            .get(c_sample)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if sample.is_empty() {
            continue;
        }
        seq += 1;
        let mut values = BTreeMap::new();
        for (ci, name) in header.iter().enumerate() {
            if name.is_empty() || ci == c_sample || ci == c_pos {
                continue;
            }
            if let Some(v) = f.get(ci).and_then(|s| parse_num(s)) {
                values.insert(name.clone(), v);
            }
        }
        rf.rows.push(Row {
            index: index_from_sample(&sample).unwrap_or(seq),
            sample,
            position: f
                .get(c_pos)
                .map(|s| s.trim().to_string())
                .unwrap_or_default(),
            values,
        });
    }

    for l in &lines[k.min(lines.len())..] {
        if let Some(rest) = l.trim().strip_prefix("Total count rate:") {
            rf.total_count_rate = rest.split_whitespace().next().and_then(parse_num);
        }
    }
    rf.plates_consistent = check_plates(&lines, &rf);

    if rf.rows.is_empty() {
        return Err(IoError::Format("no tubes in COLUMNS table".into()));
    }
    if !rf
        .rows
        .iter()
        .any(|r| r.sample.to_ascii_lowercase().starts_with("unk"))
    {
        return Err(IoError::NormalizationRun(rf.normalization.clone()));
    }
    Ok(rf)
}

/// Compare PLATES grids (if present) with the COLUMNS values, in order.
fn check_plates(lines: &[&str], rf: &RunFile) -> Option<bool> {
    let start = lines.iter().position(|l| l.trim() == "PLATES:")?;
    let mut grid = Vec::new();
    for l in &lines[start..] {
        let f: Vec<&str> = l.split('\t').map(|s| s.trim()).collect();
        let is_row = f
            .first()
            .is_some_and(|s| s.len() == 1 && s.chars().all(|c| c.is_ascii_uppercase()));
        if is_row && f.len() > 1 {
            grid.extend(
                f[1..]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .filter_map(|s| parse_num(s)),
            );
        }
    }
    if grid.is_empty() {
        return None;
    }
    let cpm: Vec<f64> = rf
        .rows
        .iter()
        .filter_map(|r| r.values.get("CCPM1").copied())
        .collect();
    Some(grid.len() == cpm.len() && grid.iter().zip(&cpm).all(|(a, b)| (a - b).abs() < 1e-9))
}

impl RunFile {
    /// Convert to an [`Assay`] with every tube as a sample (apply a layout afterwards).
    pub fn to_assay(&self) -> Assay {
        let tubes = self
            .rows
            .iter()
            .map(|r| Tube {
                index: r.index,
                position: r.position.clone(),
                cpm: r.values.get("CCPM1").copied(),
                count_err_pct: r.values.get("CCPM1%").copied(),
                role: Role::Sample,
                ..Default::default()
            })
            .collect();
        let mut a = Assay {
            meta: AssayMeta {
                run_id: self.run_id.clone(),
                protocol_no: self.protocol_no,
                protocol_name: self.protocol_name.clone(),
                counted_at: self.counted_at.clone(),
                assay_date: self
                    .counted_at
                    .split(' ')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                unit: "ng/ml".into(),
                ..Default::default()
            },
            tubes,
            ..Default::default()
        };
        a.regroup_samples(2);
        a
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps() {
        assert_eq!(
            parse_timestamp("16   Fri 18-Jan-2019  5:22").as_deref(),
            Some("2019-01-18 05:22")
        );
        assert_eq!(
            parse_timestamp("Fri  5-Jul-2019  0:04").as_deref(),
            Some("2019-07-05 00:04")
        );
        assert_eq!(parse_timestamp("nothing"), None);
    }

    #[test]
    fn minimal() {
        let txt = "C:\\x\\R1.txt\r\nCounting protocol no: 3   Mon 1-Feb-2021 10:00\r\nName: TEST\r\n\r\nCOLUMNS:\r\n========\r\n \tSAMPLE\tPOS\tCCPM1\tCCPM1%\t\r\n \tUnk_1\tA01\t100\t2.0\t\r\nAVERAGE\tUnk_1\t*\t100\t2.0\t\r\n \tUnk_2\tA02\t\t\t\r\nTotal count rate: 100 CCPM\r\nEND\r\n";
        let rf = parse(txt, "R1.txt").unwrap();
        assert_eq!(rf.run_id, "R1");
        assert_eq!(rf.protocol_no, Some(3));
        assert_eq!(rf.rows.len(), 2);
        assert_eq!(rf.skipped_summary_rows, 1);
        let a = rf.to_assay();
        assert_eq!(a.tubes[0].cpm, Some(100.0));
        assert_eq!(a.tubes[1].cpm, None);
    }

    #[test]
    fn garbage_is_an_error_not_a_panic() {
        assert!(parse("", "x").is_err());
        assert!(parse("hello\nworld", "x").is_err());
        assert!(parse("COLUMNS:\n", "x").is_err());
    }
}
