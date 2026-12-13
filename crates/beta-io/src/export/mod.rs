//! Exports: CSV, XLSX, a printable HTML report and a native PDF report.

pub mod csv;
pub mod html;
pub mod pdf;
pub mod report;
pub mod xlsx;

pub use report::{Report, build as build_report};
