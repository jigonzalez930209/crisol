//! Translation catalogs keyed by the English source text.
//!
//! An app writes its UI in English and ships one catalog per other language. A catalog is
//! text, one row per line: `context<TAB>source<TAB>translation`. Empty lines and lines
//! starting with `#` are skipped; `\t`, `\n` and `\\` are escapes. A string with no row
//! shows in English, so a catalog that falls behind never hides UI.
//!
//! ```
//! use crisol_core::locale::catalog::{Catalogs, Lang};
//! let (catalogs, problems) = Catalogs::new(&[("es", "\tSave\tGuardar\n")]);
//! assert!(problems.is_empty());
//! let es = catalogs.from_code("es").unwrap_or(Lang::EN);
//! assert_eq!(catalogs.t(es, "Save"), "Guardar");
//! assert_eq!(catalogs.t(es, "Quit"), "Quit");
//! assert_eq!(catalogs.t(Lang::EN, "Save"), "Save");
//! ```

mod rows;
mod system;

use std::collections::HashMap;

/// A language a [`Catalogs`] offers: English or one of its catalogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lang(usize);

impl Lang {
    /// English, the source language; always available.
    pub const EN: Lang = Lang(0);
}

struct Catalog {
    code: String,
    rows: HashMap<(String, String), String>,
    problems: Vec<String>,
}

/// The catalogs of one app, and the languages they make available.
pub struct Catalogs {
    catalogs: Vec<Catalog>,
}

impl std::fmt::Debug for Catalogs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let codes: Vec<&str> = self.catalogs.iter().map(|c| c.code.as_str()).collect();
        f.debug_struct("Catalogs").field("languages", &codes).finish()
    }
}

impl Catalogs {
    /// Reads `(code, text)` catalogs. Rows that break the format are skipped; each one gives
    /// a problem (`es line 3: …`) in the returned list. A code given twice keeps the first.
    pub fn new(embedded: &[(&str, &str)]) -> (Self, Vec<String>) {
        let mut catalogs: Vec<Catalog> = Vec::new();
        let mut all = Vec::new();
        for (code, text) in embedded {
            let code = code.trim().to_ascii_lowercase();
            if code.is_empty() || code == "en" || catalogs.iter().any(|c| c.code == code) {
                all.push(format!("catalog {code:?} skipped: English or given twice"));
                continue;
            }
            let (rows, problems) = rows::parse(text);
            let problems: Vec<String> = problems.into_iter().map(|p| format!("{code} {p}")).collect();
            all.extend(problems.iter().cloned());
            catalogs.push(Catalog { code, rows, problems });
        }
        (Self { catalogs }, all)
    }

    /// The translation of `source` with no context, or `source` itself.
    pub fn t<'a>(&'a self, lang: Lang, source: &'a str) -> &'a str {
        self.tc(lang, "", source)
    }

    /// The translation of `source` in `context`, or `source` itself.
    pub fn tc<'a>(&'a self, lang: Lang, context: &str, source: &'a str) -> &'a str {
        self.catalog(lang)
            .and_then(|c| c.rows.get(&(context.to_owned(), source.to_owned())))
            .map_or(source, String::as_str)
    }

    /// The language with this code (`es`, `ES`, `es-MX` all find `es`).
    pub fn from_code(&self, code: &str) -> Option<Lang> {
        let language = primary(code);
        if language == "en" {
            return Some(Lang::EN);
        }
        let i = self.catalogs.iter().position(|c| c.code == language)?;
        Some(Lang(i + 1))
    }

    /// The language's code (`en`, `es`).
    pub fn code(&self, lang: Lang) -> &str {
        self.catalog(lang).map_or("en", |c| c.code.as_str())
    }

    /// The language's name in that language (`Español`), or its code when unknown.
    pub fn name(&self, lang: Lang) -> &str {
        let code = self.code(lang);
        rows::native_name(code).unwrap_or(code)
    }

    /// English, then the catalogs sorted by code.
    pub fn languages(&self) -> Vec<Lang> {
        let mut rest: Vec<Lang> = (1..=self.catalogs.len()).map(Lang).collect();
        rest.sort_by_key(|&lang| self.code(lang).to_owned());
        std::iter::once(Lang::EN).chain(rest).collect()
    }

    /// Every problem found while reading the catalogs, for tests and startup logs.
    pub fn check_all(&self) -> Vec<String> {
        self.catalogs.iter().flat_map(|c| c.problems.iter().cloned()).collect()
    }

    /// The first of the user's preferred languages that is offered, else English.
    pub fn system_lang(&self) -> Lang {
        self.pick(&system::preferred())
    }

    /// The first of `preferred` (BCP 47 or POSIX tags) that is offered, else English.
    pub fn pick<S: AsRef<str>>(&self, preferred: &[S]) -> Lang {
        preferred
            .iter()
            .find_map(|tag| self.from_code(tag.as_ref()))
            .unwrap_or(Lang::EN)
    }

    fn catalog(&self, lang: Lang) -> Option<&Catalog> {
        lang.0.checked_sub(1).and_then(|i| self.catalogs.get(i))
    }
}

/// The language subtag of a BCP 47 or POSIX tag: `es-MX`, `es_MX.UTF-8@euro` → `es`.
fn primary(tag: &str) -> String {
    tag.split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests;
