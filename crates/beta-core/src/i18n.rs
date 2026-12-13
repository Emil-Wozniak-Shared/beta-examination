//! Translations of texts produced in Rust (issue titles, QC items, model names, report
//! labels). English is the source language and the lookup key; the catalogues are the
//! same `lang/<code>/LC_MESSAGES/beta-app.po` files the Slint UI uses, compiled into static
//! tables by `build.rs` (no runtime I/O). See docs/TRANSLATING.md.

pub(crate) struct Catalog {
    pub code: &'static str,
    pub name: &'static str,
    /// (English msgid, translation), sorted by msgid.
    pub entries: &'static [(&'static str, &'static str)],
}

include!(concat!(env!("OUT_DIR"), "/catalogs.rs"));

use std::cell::RefCell;
use std::collections::BTreeSet;

thread_local! {
    /// Texts looked up without a translation while [`audit_missing`] runs (this thread only).
    static AUDIT: RefCell<Option<(Lang, BTreeSet<String>)>> = const { RefCell::new(None) };
}

/// Run `f` and return the English texts that `lang` had no translation for during it.
/// Used by tests to prove that every text the program generates is in the catalogue.
pub fn audit_missing<R>(lang: Lang, f: impl FnOnce() -> R) -> (R, BTreeSet<String>) {
    AUDIT.with(|a| *a.borrow_mut() = Some((lang, BTreeSet::new())));
    let r = f();
    let missing = AUDIT
        .with(|a| a.borrow_mut().take())
        .map(|(_, s)| s)
        .unwrap_or_default();
    (r, missing)
}

/// Output language of texts generated in Rust: a language code with a catalogue, or English.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Lang(&'static str);

impl Default for Lang {
    /// Polish, the language of the original workbook.
    fn default() -> Self {
        Lang::PL
    }
}

impl Lang {
    /// English: the source language, always available.
    pub const EN: Lang = Lang("en");
    pub const PL: Lang = Lang("pl");

    /// Language for `code` ("pl", "en", "de", …); unknown codes give English.
    pub fn from_code(code: &str) -> Lang {
        let code = code.trim();
        CATALOGS
            .iter()
            .find(|c| c.code.eq_ignore_ascii_case(code))
            .map(|c| Lang(c.code))
            .unwrap_or(Lang::EN)
    }

    pub fn code(self) -> &'static str {
        self.0
    }

    /// Translate an English text; falls back to the text itself.
    pub fn tr(self, en: &str) -> &str {
        let found = CATALOGS.iter().find(|c| c.code == self.0).and_then(|c| {
            c.entries
                .binary_search_by(|(k, _)| (*k).cmp(en))
                .ok()
                .map(|i| c.entries[i].1)
        });
        if found.is_none() && self != Lang::EN {
            AUDIT.with(|a| {
                if let Some((lang, set)) = a.borrow_mut().as_mut()
                    && *lang == self
                {
                    set.insert(en.to_string());
                }
            });
        }
        found.unwrap_or(en)
    }

    /// Whether `en` has a translation in this language (English: always).
    pub fn has(self, en: &str) -> bool {
        self == Lang::EN || !std::ptr::eq(self.tr(en), en)
    }

    /// All languages as (code, display name): Polish first (default), English, then others.
    pub fn available() -> Vec<(&'static str, &'static str)> {
        let mut v: Vec<(&'static str, &'static str)> =
            CATALOGS.iter().map(|c| (c.code, c.name)).collect();
        v.sort_by_key(|(c, _)| (*c != "pl", *c));
        let at = usize::from(v.first().is_some_and(|(c, _)| *c == "pl"));
        v.insert(at, ("en", "English"));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_and_fallback() {
        assert_eq!(Lang::PL.tr("Missing cpm"), "Brak cpm");
        assert_eq!(Lang::EN.tr("Missing cpm"), "Missing cpm");
        assert_eq!(Lang::PL.tr("no such text"), "no such text");
        assert_eq!(Lang::from_code("PL"), Lang::PL);
        assert_eq!(Lang::from_code("xx"), Lang::EN);
        assert_eq!(
            Lang::available()[..2],
            [("pl", "Polski"), ("en", "English")]
        );
        assert!(Lang::PL.has("Missing cpm") && !Lang::PL.has("no such text"));
    }

    #[test]
    fn audit_reports_missing_texts() {
        let (v, missing) = audit_missing(Lang::PL, || {
            Lang::PL.tr("Missing cpm");
            Lang::EN.tr("not audited: other language");
            Lang::PL.tr("surely not in the catalogue")
        });
        assert_eq!(v, "surely not in the catalogue");
        assert_eq!(
            missing.into_iter().collect::<Vec<_>>(),
            ["surely not in the catalogue"]
        );
        // Outside an audit nothing is recorded.
        let ((), none) = audit_missing(Lang::PL, || ());
        assert!(none.is_empty());
    }

    #[test]
    fn catalogues_are_sorted() {
        for c in CATALOGS {
            assert!(c.entries.windows(2).all(|w| w[0].0 < w[1].0), "{}", c.code);
        }
    }
}
