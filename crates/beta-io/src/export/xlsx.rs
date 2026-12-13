//! XLSX export: sheet "Wydruk"/"Report" and "Obliczenia"/"Calculation", values only,
//! questionable cells highlighted (red = error, amber = warning, grey = info/excluded).

use std::path::Path;

use rust_xlsxwriter::{Color, Format, FormatBorder, Workbook, Worksheet, XlsxError};

use beta_core::Severity;

use super::report::{Cell, Report, Table};
use crate::error::IoError;

struct Formats {
    bold: Format,
    title: Format,
    header: Format,
}

fn cell_format(c: &Cell) -> Format {
    let mut f = Format::new();
    if c.num.is_some() {
        f = f.set_num_format(if c.decimals == 0 {
            "0".to_string()
        } else {
            format!("0.{}", "0".repeat(c.decimals))
        });
    }
    match c.severity {
        Some(Severity::Error) => f
            .set_background_color(Color::RGB(0xFFC7CE))
            .set_font_color(Color::RGB(0x9C0006)),
        Some(Severity::Warning) => f
            .set_background_color(Color::RGB(0xFFEB9C))
            .set_font_color(Color::RGB(0x9C5700)),
        Some(Severity::Info) => f.set_font_color(Color::RGB(0x808080)).set_italic(),
        None => f,
    }
}

fn write_cell(ws: &mut Worksheet, row: u32, col: u16, c: &Cell) -> Result<(), XlsxError> {
    let f = cell_format(c);
    match c.num {
        Some(v) => ws.write_number_with_format(row, col, v, &f)?,
        None => ws.write_string_with_format(row, col, &c.text, &f)?,
    };
    Ok(())
}

fn write_table(
    ws: &mut Worksheet,
    row: &mut u32,
    t: &Table,
    fm: &Formats,
) -> Result<(), XlsxError> {
    ws.write_string_with_format(*row, 0, &t.title, &fm.title)?;
    *row += 1;
    if !t.headers.is_empty() {
        for (c, h) in t.headers.iter().enumerate() {
            ws.write_string_with_format(*row, c as u16, h, &fm.header)?;
        }
        *row += 1;
    }
    for r in &t.rows {
        for (c, cell) in r.iter().enumerate() {
            write_cell(ws, *row, c as u16, cell)?;
        }
        *row += 1;
    }
    *row += 1;
    Ok(())
}

fn build(rep: &Report) -> Result<Workbook, XlsxError> {
    let fm = Formats {
        bold: Format::new().set_bold(),
        title: Format::new().set_bold().set_font_size(12),
        header: Format::new()
            .set_bold()
            .set_border_bottom(FormatBorder::Thin)
            .set_text_wrap(),
    };
    let mut wb = Workbook::new();
    // Sheet names come from the catalogue; Excel forbids []:*?/\ and > 31 characters.
    let sheet = |en: &str| -> String {
        let s: String = rep
            .lang
            .tr(en)
            .chars()
            .filter(|c| !"[]:*?/\\".contains(*c))
            .take(31)
            .collect();
        if s.trim().is_empty() {
            en.to_string()
        } else {
            s
        }
    };
    let (s1, s2) = (sheet("Printout"), sheet("Calculation"));

    let ws = wb.add_worksheet();
    ws.set_name(s1)?;
    let mut row = 0u32;
    ws.write_string_with_format(
        row,
        0,
        &rep.title,
        &Format::new().set_bold().set_font_size(14),
    )?;
    row += 2;
    for (k, v) in &rep.meta {
        ws.write_string_with_format(row, 0, k, &fm.bold)?;
        ws.write_string(row, 1, v)?;
        row += 1;
    }
    row += 1;
    for (sev, text) in &rep.run_issues {
        write_cell(ws, row, 0, &Cell::text(text.clone()).sev(Some(*sev)))?;
        row += 1;
    }
    if !rep.run_issues.is_empty() {
        row += 1;
    }
    for t in &rep.head {
        write_table(ws, &mut row, t, &fm)?;
    }
    write_table(ws, &mut row, &rep.samples, &fm)?;
    ws.set_column_width(0, 22)?;
    for c in 1..=10u16 {
        ws.set_column_width(c, 13)?;
    }
    ws.set_column_width(10, 60)?;

    let ws = wb.add_worksheet();
    ws.set_name(s2)?;
    let mut row = 0u32;
    for t in &rep.detail {
        write_table(ws, &mut row, t, &fm)?;
    }
    ws.set_column_width(0, 14)?;
    ws.set_column_width(10, 60)?;
    Ok(wb)
}

pub fn to_bytes(rep: &Report) -> Result<Vec<u8>, IoError> {
    let mut wb = build(rep).map_err(|e| IoError::Export(e.to_string()))?;
    wb.save_to_buffer()
        .map_err(|e| IoError::Export(e.to_string()))
}

pub fn save(rep: &Report, path: &Path) -> Result<(), IoError> {
    std::fs::write(path, to_bytes(rep)?)?;
    Ok(())
}
