//! CSV export (RFC 4180, comma separator, dot decimals, UTF-8 with BOM for Excel).

use super::report::Table;

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r', ';']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn table_to_csv(t: &Table) -> String {
    let mut out = String::from("\u{feff}");
    out += &t
        .headers
        .iter()
        .map(|h| quote(h))
        .collect::<Vec<_>>()
        .join(",");
    out += "\r\n";
    for row in &t.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|c| match c.num {
                // Full precision for numbers so nothing is lost in further processing.
                Some(v) => format!("{v}"),
                None if c.text == "—" => String::new(),
                None => quote(&c.text),
            })
            .collect();
        out += &cells.join(",");
        out += "\r\n";
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::report::Cell;

    #[test]
    fn quoting() {
        let t = Table {
            headers: vec!["a".into(), "b".into()],
            rows: vec![
                vec![Cell::text("x, \"y\""), Cell::num(Some(1.5), 1)],
                vec![Cell::text("—"), Cell::num(None, 1)],
            ],
            ..Default::default()
        };
        assert_eq!(
            table_to_csv(&t),
            "\u{feff}a,b\r\n\"x, \"\"y\"\"\",1.5\r\n,\r\n"
        );
    }
}
