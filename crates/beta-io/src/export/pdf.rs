//! Native PDF export (no browser needed). Renders the same [`Report`] model as the HTML
//! report, and the QC history page.
//!
//! Two passes: [`Layout`] turns the content into pages of simple drawing operations
//! ([`Op`]): text, rectangles, lines and circles. It handles wrapping, page breaks,
//! repeated table headers, shrinking wide tables and footers with page numbers. Then
//! [`render`] draws those pages with `krilla`. The layout pass is plain data, so tests can
//! check it without parsing a PDF.
//!
//! Fonts: Liberation Sans (SIL Open Font License 1.1, `fonts/LICENSE-OFL.txt`), with DejaVu
//! Sans (`fonts/LICENSE-DejaVu.txt`) for symbols Liberation lacks, are embedded and subset, so
//! the PDF looks the same on every computer.

use std::collections::HashMap;
use std::sync::OnceLock;

use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect, Transform};
use krilla::metadata::Metadata;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke, StrokeDash};
use krilla::text::{Font, TextDirection};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

use beta_core::{Lang, Severity};

use super::report::{Cell, Report, Table};
use crate::chart::{Chart, Charts, LjChart, PointStatus};
use crate::error::IoError;
use crate::text::t;

const REGULAR: &[u8] = include_bytes!("../../fonts/LiberationSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/LiberationSans-Bold.ttf");
const FALLBACK: &[u8] = include_bytes!("../../fonts/DejaVuSans.ttf");

/// A4 in points.
pub const A4: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 36.0;
/// Space reserved at the bottom of every page for the footer.
const FOOTER: f32 = 18.0;

pub type Rgb = (u8, u8, u8);
const BLACK: Rgb = (34, 34, 34);
const GREY: Rgb = (128, 128, 128);
const GRID: Rgb = (204, 204, 204);
const LIGHT: Rgb = (230, 230, 230);
const HEADER_BG: Rgb = (242, 242, 242);
const BLUE: Rgb = (31, 95, 168);
const RED: Rgb = (198, 40, 40);
const ORANGE: Rgb = (239, 143, 0);
const GREEN: Rgb = (46, 125, 50);

/// Background and text colour of a severity (same as the HTML report and the GUI).
fn sev_colors(s: Option<Severity>) -> (Option<Rgb>, Rgb) {
    match s {
        Some(Severity::Error) => (Some((255, 199, 206)), (156, 0, 6)),
        Some(Severity::Warning) => (Some((255, 235, 156)), (156, 87, 0)),
        Some(Severity::Info) => (None, GREY),
        None => (None, BLACK),
    }
}

/// One drawing operation. Coordinates in points, origin top-left, y downwards; text `y` is
/// the baseline.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Text {
        x: f32,
        y: f32,
        size: f32,
        bold: bool,
        color: Rgb,
        text: String,
        /// Rotated 90° counter-clockwise (reads bottom to top) around `(x, y)`.
        vertical: bool,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Rgb,
    },
    Line {
        pts: Vec<(f32, f32)>,
        width: f32,
        color: Rgb,
        dashed: bool,
    },
    Circle {
        x: f32,
        y: f32,
        r: f32,
        fill: Option<Rgb>,
        stroke: Option<Rgb>,
    },
    /// Clip the following operations to a rectangle until [`Op::Unclip`].
    Clip {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Unclip,
}

impl Op {
    fn shifted(mut self, dx: f32, dy: f32) -> Op {
        match &mut self {
            Op::Text { x, y, .. }
            | Op::Rect { x, y, .. }
            | Op::Circle { x, y, .. }
            | Op::Clip { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Op::Line { pts, .. } => {
                for p in pts {
                    p.0 += dx;
                    p.1 += dy;
                }
            }
            Op::Unclip => {}
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Page {
    pub ops: Vec<Op>,
}

// --- font metrics ------------------------------------------------------------------------

struct FontMetrics {
    font: FontRef<'static>,
    upem: f32,
    cache: std::sync::Mutex<HashMap<char, Option<f32>>>,
}

impl FontMetrics {
    fn new(data: &'static [u8]) -> Option<FontMetrics> {
        let font = FontRef::new(data).ok()?;
        let upem = font
            .metrics(Size::unscaled(), LocationRef::default())
            .units_per_em as f32;
        Some(FontMetrics {
            font,
            upem: upem.max(1.0),
            cache: Default::default(),
        })
    }

    /// Advance of `c` at size 1, `None` when the font has no glyph for it.
    fn advance(&self, c: char) -> Option<f32> {
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        *cache.entry(c).or_insert_with(|| {
            let gid = self.font.charmap().map(c)?;
            let gm = self
                .font
                .glyph_metrics(Size::unscaled(), LocationRef::default());
            Some(gm.advance_width(gid).unwrap_or(0.0) / self.upem)
        })
    }
}

/// The embedded fonts. Text uses Liberation Sans; characters it lacks (e.g. ∅, ∉, Greek or
/// Cyrillic letters of an added language) are drawn with DejaVu Sans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Regular,
    Bold,
    Fallback,
}

fn face_metrics(f: Face) -> Option<&'static FontMetrics> {
    static REG: OnceLock<Option<FontMetrics>> = OnceLock::new();
    static BLD: OnceLock<Option<FontMetrics>> = OnceLock::new();
    static FBK: OnceLock<Option<FontMetrics>> = OnceLock::new();
    match f {
        Face::Regular => REG.get_or_init(|| FontMetrics::new(REGULAR)).as_ref(),
        Face::Bold => BLD.get_or_init(|| FontMetrics::new(BOLD)).as_ref(),
        Face::Fallback => FBK.get_or_init(|| FontMetrics::new(FALLBACK)).as_ref(),
    }
}

fn main_face(bold: bool) -> Face {
    if bold { Face::Bold } else { Face::Regular }
}

/// The face that draws `c` with its advance at size 1; `None` when no font has it.
fn glyph(c: char, bold: bool) -> Option<(Face, f32)> {
    [main_face(bold), Face::Fallback]
        .into_iter()
        .find_map(|f| face_metrics(f)?.advance(c).map(|a| (f, a)))
}

/// Characters no embedded font can show become `?`, so the PDF never shows empty boxes.
fn printable(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_whitespace() || glyph(c, false).is_some() {
                c
            } else {
                '?'
            }
        })
        .collect()
}

/// Split text into runs drawn with one font each (whitespace joins the current run).
fn runs(s: &str, bold: bool) -> Vec<(Face, String)> {
    let mut v: Vec<(Face, String)> = Vec::new();
    for c in s.chars() {
        let face = match (glyph(c, bold), v.last()) {
            (_, Some((f, _))) if c.is_whitespace() => *f,
            (Some((f, _)), _) => f,
            (None, _) => main_face(bold),
        };
        match v.last_mut() {
            Some((f, run)) if *f == face => run.push(c),
            _ => v.push((face, c.to_string())),
        }
    }
    v
}

/// Width of `s` in points.
pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    s.chars()
        .map(|c| glyph(c, bold).map_or(0.5, |g| g.1))
        .sum::<f32>()
        * size
}

/// Greedy word wrap; words longer than the width are broken between characters.
fn wrap(s: &str, width: f32, size: f32, bold: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if text_width(&candidate, size, bold) <= width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // The word alone may still be too wide: break it.
            let mut piece = String::new();
            for c in word.chars() {
                piece.push(c);
                if text_width(&piece, size, bold) > width && piece.chars().count() > 1 {
                    piece.pop();
                    lines.push(std::mem::take(&mut piece));
                    piece.push(c);
                }
            }
            line = piece;
        }
        lines.push(line);
    }
    lines
}

// --- tables ------------------------------------------------------------------------------

const PAD_X: f32 = 3.0;
const PAD_Y: f32 = 2.0;
const SIZES: [f32; 6] = [8.0, 7.5, 7.0, 6.5, 6.0, 5.5];

fn line_h(size: f32) -> f32 {
    size * 1.22
}

struct TableLayout {
    size: f32,
    widths: Vec<f32>,
    header: Vec<Vec<String>>,
    header_h: f32,
    /// Wrapped lines per cell and the row height.
    rows: Vec<(Vec<Vec<String>>, f32)>,
}

impl TableLayout {
    fn width(&self) -> f32 {
        self.widths.iter().sum()
    }
}

fn layout_table(tb: &Table, max_w: f32) -> TableLayout {
    let ncol = tb
        .rows
        .iter()
        .map(|r| r.len())
        .chain([tb.headers.len()])
        .max()
        .unwrap_or(0);
    let cell_text = |r: &[Cell], c: usize| r.get(c).map(|x| printable(&x.text)).unwrap_or_default();
    let header: Vec<String> = (0..ncol)
        .map(|c| tb.headers.get(c).map(|h| printable(h)).unwrap_or_default())
        .collect();
    let longest_word = |s: &str, size: f32, bold: bool| {
        s.split(' ')
            .map(|w| text_width(w, size, bold))
            .fold(0.0f32, f32::max)
    };
    let mut chosen: Option<(f32, Vec<f32>)> = None;
    for (si, &size) in SIZES.iter().enumerate() {
        let last = si + 1 == SIZES.len();
        let mut natural = vec![0.0f32; ncol];
        let mut minw = vec![0.0f32; ncol];
        for c in 0..ncol {
            let hw = longest_word(&header[c], size, true);
            natural[c] = hw;
            minw[c] = hw;
            for r in &tb.rows {
                let s = cell_text(r, c);
                natural[c] = natural[c].max(text_width(&s, size, false));
                minw[c] = minw[c].max(longest_word(&s, size, false));
            }
            natural[c] += 2.0 * PAD_X;
            minw[c] += 2.0 * PAD_X;
            if last {
                // Last resort: words may be broken, columns only need a few characters.
                minw[c] = minw[c].min(2.0 * PAD_X + text_width("0000", size, false));
            }
        }
        let total: f32 = natural.iter().sum();
        if total <= max_w {
            chosen = Some((size, natural));
            break;
        }
        if minw.iter().sum::<f32>() <= max_w || last {
            // Cap the widest columns at a common limit so the table fits (water filling).
            let fit = |cap: f32| -> f32 {
                natural
                    .iter()
                    .zip(&minw)
                    .map(|(n, m)| n.min(cap).max(*m))
                    .sum()
            };
            let (mut lo, mut hi) = (0.0f32, natural.iter().fold(0.0f32, |a, b| a.max(*b)));
            for _ in 0..40 {
                let mid = (lo + hi) / 2.0;
                if fit(mid) > max_w {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let mut widths: Vec<f32> = natural
                .iter()
                .zip(&minw)
                .map(|(n, m)| n.min(lo).max(*m))
                .collect();
            // Never wider than the page, even if every column is at its minimum.
            let sum: f32 = widths.iter().sum();
            if sum > max_w && sum > 0.0 {
                for w in &mut widths {
                    *w *= max_w / sum;
                }
            }
            chosen = Some((size, widths));
            break;
        }
    }
    let (size, widths) = chosen.unwrap_or((SIZES[0], vec![]));
    let inner = |c: usize| (widths[c] - 2.0 * PAD_X).max(1.0);
    let lh = line_h(size);
    let header_lines: Vec<Vec<String>> = (0..ncol)
        .map(|c| {
            if header[c].is_empty() {
                vec![]
            } else {
                wrap(&header[c], inner(c), size, true)
            }
        })
        .collect();
    let header_h = if tb.headers.is_empty() {
        0.0
    } else {
        header_lines.iter().map(|l| l.len()).max().unwrap_or(1) as f32 * lh + 2.0 * PAD_Y
    };
    let rows = tb
        .rows
        .iter()
        .map(|r| {
            let cells: Vec<Vec<String>> = (0..ncol)
                .map(|c| wrap(&cell_text(r, c), inner(c), size, false))
                .collect();
            let h =
                cells.iter().map(|l| l.len()).max().unwrap_or(1).max(1) as f32 * lh + 2.0 * PAD_Y;
            (cells, h)
        })
        .collect();
    TableLayout {
        size,
        widths,
        header: header_lines,
        header_h,
        rows,
    }
}

/// Text style of a table cell: size, bold, colour, right-aligned.
type CellStyle = (f32, bool, Rgb, bool);

fn draw_cell_lines(
    ops: &mut Vec<Op>,
    lines: &[String],
    (x, y, w): (f32, f32, f32),
    style: CellStyle,
) {
    let (size, bold, color, right) = style;
    let lh = line_h(size);
    for (i, l) in lines.iter().enumerate() {
        let tw = text_width(l, size, bold);
        let tx = if right { x + w - PAD_X - tw } else { x + PAD_X };
        ops.push(Op::Text {
            x: tx,
            y: y + PAD_Y + i as f32 * lh + size * 0.9,
            size,
            bold,
            color,
            text: l.clone(),
            vertical: false,
        });
    }
}

fn grid_rect(ops: &mut Vec<Op>, x: f32, y: f32, w: f32, h: f32) {
    ops.push(Op::Line {
        pts: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
        width: 0.5,
        color: GRID,
        dashed: false,
    });
}

fn draw_header(ops: &mut Vec<Op>, tl: &TableLayout, x: f32, y: f32) {
    if tl.header_h <= 0.0 {
        return;
    }
    let mut cx = x;
    for (c, w) in tl.widths.iter().enumerate() {
        ops.push(Op::Rect {
            x: cx,
            y,
            w: *w,
            h: tl.header_h,
            fill: HEADER_BG,
        });
        grid_rect(ops, cx, y, *w, tl.header_h);
        draw_cell_lines(
            ops,
            &tl.header[c],
            (cx, y, *w),
            (tl.size, true, BLACK, false),
        );
        cx += w;
    }
}

fn draw_row(ops: &mut Vec<Op>, tl: &TableLayout, tb: &Table, ri: usize, x: f32, y: f32) {
    let (cells, h) = &tl.rows[ri];
    let mut cx = x;
    for (c, w) in tl.widths.iter().enumerate() {
        let cell = tb.rows[ri].get(c);
        let (bg, fg) = sev_colors(cell.and_then(|c| c.severity));
        if let Some(bg) = bg {
            ops.push(Op::Rect {
                x: cx,
                y,
                w: *w,
                h: *h,
                fill: bg,
            });
        }
        grid_rect(ops, cx, y, *w, *h);
        let right = cell.is_some_and(|c| c.num.is_some());
        draw_cell_lines(ops, &cells[c], (cx, y, *w), (tl.size, false, fg, right));
        cx += w;
    }
}

// --- page layout -------------------------------------------------------------------------

/// Pages of drawing operations, filled top to bottom.
pub struct Layout {
    pub size: (f32, f32),
    pub pages: Vec<Page>,
    y: f32,
}

/// A piece of content that is never split across pages (small tables, charts). Blocks are
/// placed side by side while they fit.
struct Block {
    w: f32,
    h: f32,
    ops: Vec<Op>,
}

impl Layout {
    pub fn new(size: (f32, f32)) -> Layout {
        Layout {
            size,
            pages: vec![Page::default()],
            y: MARGIN,
        }
    }

    fn content_w(&self) -> f32 {
        self.size.0 - 2.0 * MARGIN
    }

    fn bottom(&self) -> f32 {
        self.size.1 - MARGIN - FOOTER
    }

    fn ops(&mut self) -> &mut Vec<Op> {
        if self.pages.is_empty() {
            self.pages.push(Page::default());
        }
        let last = self.pages.len() - 1;
        &mut self.pages[last].ops
    }

    pub fn new_page(&mut self) {
        self.pages.push(Page::default());
        self.y = MARGIN;
    }

    /// Start a new page unless `h` still fits (content at the top of a page always "fits").
    fn ensure(&mut self, h: f32) {
        if self.y + h > self.bottom() && self.y > MARGIN + 0.5 {
            self.new_page();
        }
    }

    pub fn gap(&mut self, h: f32) {
        self.y += h;
    }

    /// Wrapped paragraph, optionally on a coloured background.
    pub fn paragraph(&mut self, text: &str, size: f32, bold: bool, sev: Option<Severity>) {
        let (bg, fg) = sev_colors(sev);
        let w = self.content_w();
        let lines = wrap(&printable(text), w - 2.0 * PAD_X, size, bold);
        let lh = line_h(size);
        for l in lines {
            self.ensure(lh + 2.0);
            let y = self.y;
            if let Some(bg) = bg {
                self.ops().push(Op::Rect {
                    x: MARGIN,
                    y,
                    w,
                    h: lh + 2.0,
                    fill: bg,
                });
            }
            self.ops().push(Op::Text {
                x: MARGIN + PAD_X,
                y: y + 1.0 + size * 0.9,
                size,
                bold,
                color: fg,
                text: l,
                vertical: false,
            });
            self.y += lh + 2.0;
        }
    }

    pub fn heading(&mut self, text: &str, size: f32) {
        self.ensure(line_h(size) * 3.0);
        self.gap(size * 0.4);
        self.paragraph(text, size, true, None);
        self.gap(2.0);
    }

    /// Key/value lines (report header): bold keys in one column.
    pub fn key_values(&mut self, kv: &[(String, String)]) {
        let size = 9.0;
        let kw = kv
            .iter()
            .map(|(k, _)| text_width(&printable(k), size, true))
            .fold(0.0f32, f32::max)
            + 10.0;
        let lh = line_h(size);
        for (k, v) in kv.iter().filter(|(_, v)| !v.is_empty()) {
            let lines = wrap(&printable(v), self.content_w() - kw, size, false);
            self.ensure(lh * lines.len() as f32);
            let y = self.y + size * 0.9;
            self.ops().push(Op::Text {
                x: MARGIN,
                y,
                size,
                bold: true,
                color: BLACK,
                text: printable(k),
                vertical: false,
            });
            for (i, l) in lines.into_iter().enumerate() {
                self.ops().push(Op::Text {
                    x: MARGIN + kw,
                    y: y + i as f32 * lh,
                    size,
                    bold: false,
                    color: BLACK,
                    text: l,
                    vertical: false,
                });
                self.y += lh;
            }
        }
    }

    /// A table that may continue on the next pages (the header is repeated).
    pub fn table(&mut self, tb: &Table) {
        let tl = layout_table(tb, self.content_w());
        let first = tl.rows.first().map_or(0.0, |r| r.1);
        // Keep the title with the header and the first row (no orphaned headings).
        let title_h = if tb.title.is_empty() {
            0.0
        } else {
            line_h(10.0) * 2.0 + 6.0
        };
        self.ensure(title_h + tl.header_h + first);
        if !tb.title.is_empty() {
            self.heading(&tb.title, 10.0);
        }
        if tl.widths.is_empty() {
            return;
        }
        self.ensure(tl.header_h + first);
        let y = self.y;
        draw_header(self.ops(), &tl, MARGIN, y);
        self.y += tl.header_h;
        for ri in 0..tl.rows.len() {
            let h = tl.rows[ri].1;
            if self.y + h > self.bottom() {
                self.new_page();
                let y = self.y;
                draw_header(self.ops(), &tl, MARGIN, y);
                self.y += tl.header_h;
            }
            let y = self.y;
            draw_row(self.ops(), &tl, tb, ri, MARGIN, y);
            self.y += h;
        }
        self.gap(6.0);
    }

    /// Place unsplittable blocks left to right, wrapping to the next line or page.
    fn blocks(&mut self, blocks: Vec<Block>) {
        let gap = 14.0;
        let mut x = MARGIN;
        let mut line_h = 0.0f32;
        for b in blocks {
            if x > MARGIN && x + b.w > MARGIN + self.content_w() {
                self.y += line_h + gap;
                x = MARGIN;
                line_h = 0.0;
            }
            if x == MARGIN {
                self.ensure(b.h);
            } else if self.y + b.h > self.bottom() {
                self.new_page();
                x = MARGIN;
                line_h = 0.0;
            }
            let y = self.y;
            let ops = self.ops();
            ops.extend(b.ops.into_iter().map(|o| o.shifted(x, y)));
            x += b.w + gap;
            line_h = line_h.max(b.h);
        }
        self.y += line_h + gap;
    }

    /// Footer on every page: `left` and "page n / N".
    pub fn footers(&mut self, left: &str, page_word: &str) {
        let n = self.pages.len();
        let (w, h) = self.size;
        for (i, p) in self.pages.iter_mut().enumerate() {
            let right = format!("{page_word} {} / {n}", i + 1);
            let size = 7.0;
            let y = h - MARGIN + 4.0;
            p.ops.push(Op::Text {
                x: MARGIN,
                y,
                size,
                bold: false,
                color: GREY,
                text: printable(left),
                vertical: false,
            });
            p.ops.push(Op::Text {
                x: w - MARGIN - text_width(&right, size, false),
                y,
                size,
                bold: false,
                color: GREY,
                text: right,
                vertical: false,
            });
        }
    }
}

/// A small table as an unsplittable block (with its title).
fn table_block(tb: &Table, max_w: f32) -> Block {
    let tl = layout_table(tb, max_w);
    let mut ops = Vec::new();
    let mut y = 0.0;
    let title_size = 10.0;
    if !tb.title.is_empty() {
        let title = printable(&tb.title);
        ops.push(Op::Text {
            x: 0.0,
            y: title_size * 0.9,
            size: title_size,
            bold: true,
            color: BLACK,
            text: title.clone(),
            vertical: false,
        });
        y += line_h(title_size) + 3.0;
    }
    draw_header(&mut ops, &tl, 0.0, y);
    y += tl.header_h;
    for ri in 0..tl.rows.len() {
        draw_row(&mut ops, &tl, tb, ri, 0.0, y);
        y += tl.rows[ri].1;
    }
    let title_w = text_width(&printable(&tb.title), title_size, true);
    Block {
        w: tl.width().max(title_w),
        h: y,
        ops,
    }
}

fn plot_frame(ops: &mut Vec<Op>, x: f32, y: f32, w: f32, h: f32) {
    ops.push(Op::Line {
        pts: vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)],
        width: 0.6,
        color: (153, 153, 153),
        dashed: false,
    });
}

fn small_text(x: f32, y: f32, s: &str, color: Rgb) -> Op {
    Op::Text {
        x,
        y,
        size: 7.0,
        bold: false,
        color,
        text: printable(s),
        vertical: false,
    }
}

/// Calibration chart (same geometry as the GUI and the HTML report).
fn chart_block(c: &Chart, w: f32, h: f32, title: &str, x_label: &str, y_label: &str) -> Block {
    let mut ops = Vec::new();
    let top = line_h(10.0) + 3.0;
    ops.push(Op::Text {
        x: 0.0,
        y: 9.0,
        size: 10.0,
        bold: true,
        color: BLACK,
        text: printable(title),
        vertical: false,
    });
    let (ml, mr, mt, mb) = (40.0, 8.0, top + 4.0, 30.0);
    let (pw, ph) = (w - ml - mr, h - mt - mb);
    let sx = |x: f64| ml + x as f32 * pw;
    let sy = |y: f64| mt + y as f32 * ph;
    for tk in &c.x_ticks {
        ops.push(Op::Line {
            pts: vec![(sx(tk.pos), mt), (sx(tk.pos), mt + ph)],
            width: 0.4,
            color: LIGHT,
            dashed: false,
        });
        let tw = text_width(&tk.label, 7.0, false);
        ops.push(small_text(
            sx(tk.pos) - tw / 2.0,
            mt + ph + 9.0,
            &tk.label,
            BLACK,
        ));
    }
    for tk in &c.y_ticks {
        ops.push(Op::Line {
            pts: vec![(ml, sy(tk.pos)), (ml + pw, sy(tk.pos))],
            width: 0.4,
            color: LIGHT,
            dashed: false,
        });
        let tw = text_width(&tk.label, 7.0, false);
        ops.push(small_text(
            ml - 3.0 - tw,
            sy(tk.pos) + 2.5,
            &tk.label,
            BLACK,
        ));
    }
    plot_frame(&mut ops, ml, mt, pw, ph);
    for y in &c.ref_lines {
        ops.push(Op::Line {
            pts: vec![(ml, sy(*y)), (ml + pw, sy(*y))],
            width: 0.8,
            color: (85, 85, 85),
            dashed: false,
        });
    }
    ops.push(Op::Clip {
        x: ml,
        y: mt,
        w: pw,
        h: ph,
    });
    for seg in &c.curve {
        ops.push(Op::Line {
            pts: seg
                .iter()
                .map(|(x, y)| (sx(*x), sy(y.clamp(-10.0, 11.0))))
                .collect(),
            width: 1.2,
            color: BLUE,
            dashed: false,
        });
    }
    for p in &c.points {
        let (fill, stroke) = match p.status {
            PointStatus::Used => (Some(BLUE), Some(BLUE)),
            PointStatus::Dropped => (Some((255, 255, 255)), Some(RED)),
            PointStatus::Excluded => (Some((255, 255, 255)), Some(GREY)),
        };
        ops.push(Op::Circle {
            x: sx(p.x),
            y: sy(p.y),
            r: 2.8,
            fill,
            stroke,
        });
    }
    ops.push(Op::Unclip);
    if !c.equation.is_empty() {
        // Trendline text, top right inside the plot, smaller when it would not fit.
        let eq = printable(&c.equation);
        let size = (7.0 * (pw - 8.0) / text_width(&eq, 7.0, false).max(1.0)).min(7.0);
        let ew = text_width(&eq, size, false);
        ops.push(Op::Text {
            x: ml + pw - 4.0 - ew,
            y: mt + 4.0 + size,
            size,
            bold: false,
            color: BLUE,
            text: eq,
            vertical: false,
        });
    }
    let xw = text_width(&printable(x_label), 7.5, false);
    ops.push(Op::Text {
        x: ml + pw / 2.0 - xw / 2.0,
        y: h - 4.0,
        size: 7.5,
        bold: false,
        color: BLACK,
        text: printable(x_label),
        vertical: false,
    });
    let yw = text_width(&printable(y_label), 7.5, false);
    ops.push(Op::Text {
        x: 9.0,
        y: mt + ph / 2.0 + yw / 2.0,
        size: 7.5,
        bold: false,
        color: BLACK,
        text: printable(y_label),
        vertical: true,
    });
    Block { w, h, ops }
}

/// Levey–Jennings chart; `labels` are the run ids of the series.
fn lj_block(c: &LjChart, labels: &[String], w: f32, h: f32, y_label: &str) -> Block {
    let mut ops = Vec::new();
    let (ml, mr, mt, mb) = (46.0, 62.0, 14.0, 52.0);
    let (pw, ph) = (w - ml - mr, h - mt - mb);
    let sx = |x: f64| ml + x as f32 * pw;
    let sy = |y: f64| mt + y as f32 * ph;
    ops.push(small_text(ml, 9.0, y_label, BLACK));
    for tk in &c.y_ticks {
        let tw = text_width(&tk.label, 7.0, false);
        ops.push(small_text(
            ml - 3.0 - tw,
            sy(tk.pos) + 2.5,
            &tk.label,
            BLACK,
        ));
    }
    plot_frame(&mut ops, ml, mt, pw, ph);
    for l in &c.levels {
        let color = match l.k.abs() {
            0 => GREEN,
            1 => (158, 158, 158),
            2 => ORANGE,
            _ => RED,
        };
        ops.push(Op::Line {
            pts: vec![(ml, sy(l.pos)), (ml + pw, sy(l.pos))],
            width: if l.k == 0 { 0.9 } else { 0.6 },
            color,
            dashed: l.k != 0,
        });
        ops.push(small_text(ml + pw + 3.0, sy(l.pos) + 2.5, &l.label, color));
    }
    ops.push(Op::Clip {
        x: ml,
        y: mt,
        w: pw,
        h: ph,
    });
    if c.line.len() > 1 {
        ops.push(Op::Line {
            pts: c.line.iter().map(|(x, y)| (sx(*x), sy(*y))).collect(),
            width: 0.8,
            color: BLUE,
            dashed: false,
        });
    }
    for p in &c.points {
        let fill = match p.severity {
            Some(Severity::Error) => RED,
            Some(Severity::Warning) => ORANGE,
            _ => BLUE,
        };
        ops.push(Op::Circle {
            x: sx(p.x),
            y: sy(p.y),
            r: 2.6,
            fill: Some(fill),
            stroke: None,
        });
    }
    ops.push(Op::Unclip);
    // Run ids, vertical, every k-th one so they never overlap; flagged runs always.
    let step = (c.points.len() as f32 * 9.0 / pw).ceil().max(1.0) as usize;
    for (rank, p) in c.points.iter().enumerate() {
        if rank % step != 0 && p.severity.is_none() {
            continue;
        }
        let label = labels.get(p.index).cloned().unwrap_or_default();
        let tw = text_width(&printable(&label), 6.5, false).min(mb - 6.0);
        ops.push(Op::Text {
            x: sx(p.x) + 2.3,
            y: mt + ph + 4.0 + tw,
            size: 6.5,
            bold: false,
            color: BLACK,
            text: printable(&label),
            vertical: true,
        });
    }
    Block { w, h, ops }
}

// --- documents ---------------------------------------------------------------------------

/// Pages of the run report (A4 portrait): header, issues, small tables and the curve, the
/// samples, then the calculation details on a new page.
pub fn layout_report(rep: &Report, ch: &Charts, lang: Lang) -> Layout {
    let mut l = Layout::new(A4);
    l.paragraph(&rep.title, 15.0, true, None);
    l.gap(4.0);
    l.key_values(&rep.meta);
    l.gap(4.0);
    for (s, text) in &rep.run_issues {
        l.paragraph(text, 8.0, false, Some(*s));
        l.gap(1.0);
    }
    l.gap(6.0);
    let max_w = l.content_w();
    let mut blocks: Vec<Block> = rep.head.iter().map(|tb| table_block(tb, max_w)).collect();
    blocks.push(chart_block(
        &ch.calibration,
        258.0,
        200.0,
        t(lang, "Calibration curve"),
        &format!("{} [{}]", t(lang, "Dose"), rep.unit),
        "logit (%B)",
    ));
    if !ch.backfit.points.is_empty() {
        blocks.push(chart_block(
            &ch.backfit,
            258.0,
            200.0,
            t(lang, "Readout error of the standards"),
            &format!("{} [{}]", t(lang, "Standard point (dose)"), rep.unit),
            t(lang, "Difference [%]"),
        ));
    }
    l.blocks(blocks);
    l.table(&rep.samples);
    if !rep.detail.is_empty() {
        l.new_page();
        for tb in &rep.detail {
            l.table(tb);
        }
    }
    l.footers(
        &format!(
            "{} Beta Examination {} · {}",
            t(lang, "Generated by"),
            env!("CARGO_PKG_VERSION"),
            rep.title
        ),
        t(lang, "Page"),
    );
    l
}

/// Pages of the QC history (A4 landscape): chart, notes and table of one metric.
pub fn layout_history(
    title: &str,
    lj: &LjChart,
    labels: &[String],
    y_label: &str,
    notes: &[(Option<Severity>, String)],
    tb: &Table,
    lang: Lang,
) -> Layout {
    let mut l = Layout::new((A4.1, A4.0));
    l.paragraph(title, 14.0, true, None);
    l.gap(4.0);
    let w = l.content_w();
    l.blocks(vec![lj_block(lj, labels, w, 250.0, y_label)]);
    for (s, text) in notes {
        l.paragraph(text, 8.0, false, *s);
        l.gap(1.0);
    }
    l.gap(6.0);
    l.table(tb);
    l.footers(
        &format!(
            "{} Beta Examination {} · {title}",
            t(lang, "Generated by"),
            env!("CARGO_PKG_VERSION")
        ),
        t(lang, "Page"),
    );
    l
}

// --- rendering ---------------------------------------------------------------------------

fn fill(c: Rgb) -> Fill {
    Fill {
        paint: rgb::Color::new(c.0, c.1, c.2).into(),
        opacity: NormalizedF32::ONE,
        rule: Default::default(),
    }
}

fn stroke(c: Rgb, width: f32, dashed: bool) -> Stroke {
    Stroke {
        paint: rgb::Color::new(c.0, c.1, c.2).into(),
        width,
        dash: dashed.then(|| StrokeDash {
            array: vec![3.0, 2.0],
            offset: 0.0,
        }),
        ..Default::default()
    }
}

fn circle(x: f32, y: f32, r: f32) -> Option<krilla::geom::Path> {
    // Four cubic Béziers (k = 0.5523 · r).
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.cubic_to(x + r, y + k, x + k, y + r, x, y + r);
    pb.cubic_to(x - k, y + r, x - r, y + k, x - r, y);
    pb.cubic_to(x - r, y - k, x - k, y - r, x, y - r);
    pb.cubic_to(x + k, y - r, x + r, y - k, x + r, y);
    pb.close();
    pb.finish()
}

/// Draw the pages into a PDF.
pub fn render(layout: &Layout, title: &str, lang: Lang) -> Result<Vec<u8>, IoError> {
    let font_err = || IoError::Export("embedded font could not be loaded".into());
    let regular = Font::new(REGULAR.into(), 0).ok_or_else(font_err)?;
    let bold = Font::new(BOLD.into(), 0).ok_or_else(font_err)?;
    let fallback = Font::new(FALLBACK.into(), 0).ok_or_else(font_err)?;
    let mut doc = Document::new();
    doc.set_metadata(
        Metadata::new()
            .title(title.to_string())
            .language(lang.code().to_string())
            .creator(format!("Beta Examination {}", env!("CARGO_PKG_VERSION"))),
    );
    let (pw, ph) = layout.size;
    for page in &layout.pages {
        let settings = PageSettings::from_wh(pw, ph)
            .ok_or_else(|| IoError::Export("invalid page size".into()))?;
        let mut p = doc.start_page_with(settings);
        let mut s = p.surface();
        let mut clips = 0usize;
        for op in &page.ops {
            match op {
                Op::Text {
                    x,
                    y,
                    size,
                    bold: b,
                    color,
                    text,
                    vertical,
                } => {
                    s.set_fill(Some(fill(*color)));
                    s.set_stroke(None);
                    // Text along its own x axis from (0, 0); rotated for vertical labels.
                    let t = if *vertical {
                        Transform::from_row(0.0, -1.0, 1.0, 0.0, *x, *y)
                    } else {
                        Transform::from_translate(*x, *y)
                    };
                    s.push_transform(&t);
                    let mut dx = 0.0;
                    for (face, run) in runs(text, *b) {
                        let font = match face {
                            Face::Regular => regular.clone(),
                            Face::Bold => bold.clone(),
                            Face::Fallback => fallback.clone(),
                        };
                        s.draw_text(
                            Point::from_xy(dx, 0.0),
                            font,
                            *size,
                            &run,
                            false,
                            TextDirection::Auto,
                        );
                        dx += text_width(&run, *size, *b);
                    }
                    s.pop();
                }
                Op::Rect {
                    x,
                    y,
                    w,
                    h,
                    fill: c,
                } => {
                    if let Some(r) = Rect::from_xywh(*x, *y, *w, *h) {
                        let mut pb = PathBuilder::new();
                        pb.push_rect(r);
                        if let Some(path) = pb.finish() {
                            s.set_fill(Some(fill(*c)));
                            s.set_stroke(None);
                            s.draw_path(&path);
                        }
                    }
                }
                Op::Line {
                    pts,
                    width,
                    color,
                    dashed,
                } => {
                    let mut pb = PathBuilder::new();
                    for (i, (x, y)) in pts.iter().enumerate() {
                        if !x.is_finite() || !y.is_finite() {
                            continue;
                        }
                        if i == 0 {
                            pb.move_to(*x, *y);
                        } else {
                            pb.line_to(*x, *y);
                        }
                    }
                    if let Some(path) = pb.finish() {
                        s.set_fill(None);
                        s.set_stroke(Some(stroke(*color, *width, *dashed)));
                        s.draw_path(&path);
                    }
                }
                Op::Circle {
                    x,
                    y,
                    r,
                    fill: f,
                    stroke: st,
                } => {
                    if let Some(path) = circle(*x, *y, *r) {
                        s.set_fill(f.map(fill));
                        s.set_stroke(st.map(|c| stroke(c, 1.0, false)));
                        s.draw_path(&path);
                    }
                }
                Op::Clip { x, y, w, h } => {
                    if let Some(r) = Rect::from_xywh(*x, *y, *w, *h) {
                        let mut pb = PathBuilder::new();
                        pb.push_rect(r);
                        if let Some(path) = pb.finish() {
                            s.push_clip_path(&path, &Default::default());
                            clips += 1;
                        }
                    }
                }
                Op::Unclip => {
                    if clips > 0 {
                        s.pop();
                        clips -= 1;
                    }
                }
            }
        }
        while clips > 0 {
            s.pop();
            clips -= 1;
        }
        s.finish();
        p.finish();
    }
    doc.finish()
        .map_err(|e| IoError::Export(format!("PDF: {e:?}")))
}

/// The run report as PDF bytes.
pub fn report_pdf(rep: &Report, ch: &Charts, lang: Lang) -> Result<Vec<u8>, IoError> {
    render(&layout_report(rep, ch, lang), &rep.title, lang)
}

/// Write the run report as a PDF file.
pub fn save(rep: &Report, ch: &Charts, lang: Lang, path: &std::path::Path) -> Result<(), IoError> {
    std::fs::write(path, report_pdf(rep, ch, lang)?)?;
    Ok(())
}

/// Characters of `s` that no embedded font can show (they would print as `?`).
pub fn missing_glyphs(s: &str) -> Vec<char> {
    let mut v: Vec<char> = s
        .chars()
        .filter(|c| !c.is_whitespace() && glyph(*c, false).is_none())
        .collect();
    v.sort();
    v.dedup();
    v
}
