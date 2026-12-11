use super::*;

const ES: &str = "# comment\n\tFile\tArchivo\nmenu\tOpen\tAbrir menú\n\tOpen\tAbrir\n\tHi {name}\tHola {name}\n";

fn catalogs() -> Catalogs {
    let (catalogs, problems) = Catalogs::new(&[("es", ES), ("fr", "\tFile\tFichier\n")]);
    assert!(problems.is_empty(), "{problems:?}");
    catalogs
}

#[test]
fn translates_and_falls_back_to_english() {
    let c = catalogs();
    let es = c.from_code("es").unwrap_or(Lang::EN);
    assert_ne!(es, Lang::EN);
    assert_eq!(c.t(es, "File"), "Archivo");
    assert_eq!(c.t(es, "Open"), "Abrir");
    assert_eq!(c.tc(es, "menu", "Open"), "Abrir menú");
    assert_eq!(c.t(es, "Hi {name}"), "Hola {name}");
    assert_eq!(c.t(es, "Missing"), "Missing");
    assert_eq!(c.t(Lang::EN, "File"), "File");
}

#[test]
fn codes_names_and_order() {
    let c = catalogs();
    assert_eq!(c.from_code("ES-mx"), c.from_code("es"));
    assert_eq!(c.from_code("es_ES.UTF-8"), c.from_code("es"));
    assert_eq!(c.from_code("en-GB"), Some(Lang::EN));
    assert_eq!(c.from_code("de"), None);
    let codes: Vec<&str> = c.languages().into_iter().map(|l| c.code(l)).collect();
    assert_eq!(codes, ["en", "es", "fr"]);
    let es = c.from_code("es").unwrap_or(Lang::EN);
    assert_eq!(c.name(es), "Español");
    assert_eq!(c.name(Lang::EN), "English");
}

#[test]
fn pick_takes_the_first_offered_language() {
    let c = catalogs();
    assert_eq!(c.pick(&["de-DE", "fr_FR", "es"]), c.from_code("fr").unwrap_or(Lang::EN));
    assert_eq!(c.pick(&["C", "ja"]), Lang::EN);
    let _ = c.system_lang();
}

#[test]
fn bad_rows_are_skipped_and_reported() {
    let text = "\tA\n\tB\t\n\tC\tCe {x}\n\tD\tDe\n\tD\tOtra\n\tE\\q\tE\n\tF\\tG\tEfe\\nGe\n";
    let (c, problems) = Catalogs::new(&[("es", text), ("en", "\tX\tY\n")]);
    assert_eq!(problems.len(), 6, "{problems:?}");
    assert_eq!(c.check_all().len(), 5);
    let es = c.from_code("es").unwrap_or(Lang::EN);
    assert_eq!(c.t(es, "D"), "De");
    assert_eq!(c.t(es, "C"), "C");
    assert_eq!(c.t(es, "F\tG"), "Efe\nGe");
}
