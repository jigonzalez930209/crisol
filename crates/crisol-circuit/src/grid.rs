//! Catalog grid model and row-status helpers (`grid/circuit-grid.ts`).

use crate::domain::{CircuitGridRow, CircuitNode};
use crate::parser::{ValidateOptions, parse_boukamp, validate_with};
use crate::units::{format_param_with_unit, param_unit_spec};

/// An equivalent circuit entry in the catalog grid view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CircuitCatalogItem {
    /// Stable identifier (e.g., `"randles"`).
    pub id: String,
    /// Human-readable circuit name.
    pub name: String,
    /// Boukamp DSL string.
    pub dsl: String,
    /// Short physical / electrochemical description.
    pub description: String,
    /// Category label (e.g., `"Electrochemistry"`, `"Dielectric"`).
    pub category: String,
    /// Searchable tags.
    pub tags: Vec<String>,
}

/// Filter criteria for [`filter_catalog`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogFilter {
    /// Case-insensitive substring query across name, DSL, description, category, and tags.
    pub query: String,
    /// Optional exact category filter (`None` or empty means all categories).
    pub category: Option<String>,
}

/// Validation status for a [`CircuitGridRow`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridRowStatus {
    /// True if the DSL failed to lex or parse.
    pub parse_error: bool,
    /// True if parsing failed or validation produced errors.
    pub has_errors: bool,
    /// True if validation produced warnings.
    pub has_warnings: bool,
}

/// Built-in catalog of standard EIS equivalent circuits.
pub fn default_catalog() -> Vec<CircuitCatalogItem> {
    vec![
        item(
            "randles",
            "Randles Cell",
            "R0{10}-p(R1{100},C1{1e-5})",
            "Solution resistance in series with charge-transfer resistance and double-layer capacitance.",
            "Electrochemistry",
            &["randles", "double-layer", "charge-transfer"],
        ),
        item(
            "randles-cpe",
            "Randles (CPE)",
            "R0{10}-p(R1{100},Q1{5e-5,0.85})",
            "Randles cell using a constant phase element for depressed semicircle dispersion.",
            "Electrochemistry",
            &["randles", "cpe", "dispersion"],
        ),
        item(
            "randles-warburg",
            "Randles + Warburg",
            "R0{10}-p(R1{100}-W1{50},C1{1e-5})",
            "Randles circuit with semi-infinite Warburg diffusion in the faradaic branch.",
            "Diffusion",
            &["randles", "warburg", "diffusion"],
        ),
        item(
            "warburg-open",
            "Finite-Space Warburg (Open)",
            "R0{10}-p(R1{100}-Wo1{0.05,0.1},Q1{5e-5,0.85})",
            "Reflective (blocking) finite-length diffusion boundary condition.",
            "Diffusion",
            &["warburg", "open", "blocking"],
        ),
        item(
            "warburg-short",
            "Finite-Length Warburg (Short)",
            "R0{10}-p(R1{100}-Ws1{0.05,0.1},Q1{5e-5,0.85})",
            "Transmissive finite-length diffusion boundary condition.",
            "Diffusion",
            &["warburg", "short", "transmissive"],
        ),
        item(
            "voigt-2",
            "Two-Time-Constant Voigt",
            "R0{10}-p(R1{100},C1{1e-5})-p(R2{250},C2{1e-4})",
            "Two RC Voigt elements in series representing distinct relaxation processes.",
            "Multi-Time-Constant",
            &["voigt", "rc", "series"],
        ),
        item(
            "coating",
            "Coated Metal (Nested)",
            "R0{10}-p(C1{1e-8},R1{1000}-p(R2{5000},C2{1e-5}))",
            "Pore resistance and coating capacitance coupled to substrate corrosion.",
            "Coatings",
            &["coating", "nested", "corrosion"],
        ),
        item(
            "gerischer",
            "Gerischer Impedance",
            "R0{10}-G1{100,0.5}",
            "Coupled diffusion and homogeneous chemical reaction.",
            "Diffusion",
            &["gerischer", "reaction", "diffusion"],
        ),
        item(
            "pdw",
            "Parallel Diffusion Warburg",
            "R0{10}-Pdw1{10,50,0.5,0.2}",
            "Parallel diffusion-warburg element for porous electrodes.",
            "Diffusion",
            &["pdw", "porous", "diffusion"],
        ),
        item(
            "cole-cole",
            "Cole-Cole",
            "R0{10}-CC1{100,1e-3,0.8}",
            "Symmetric dielectric dispersion model.",
            "Dielectric",
            &["cole-cole", "dielectric", "relaxation"],
        ),
        item(
            "havriliak-negami",
            "Havriliak-Negami",
            "R0{10}-HN1{100,1e-3,0.8,0.9}",
            "Asymmetric and broadened dielectric relaxation model.",
            "Dielectric",
            &["havriliak-negami", "dielectric", "relaxation"],
        ),
        item(
            "inductive-loop",
            "Inductive Loop",
            "R0{10}-p(R1{100},C1{1e-5},R2{50}-L1{1e-3})",
            "Adsorption/relaxation loop producing low-frequency inductive behaviour.",
            "Electrochemistry",
            &["inductor", "adsorption", "loop"],
        ),
        item(
            "debye-single",
            "Debye Dielectric",
            "C0{1e-12}-p(R1{1e6},C1{1e-10})",
            "Ideal single-relaxation dielectric response in parallel with geometric capacitance.",
            "Dielectric",
            &["debye", "dielectric", "picofarad"],
        ),
        item(
            "li-ion-sei",
            "Li-Ion Battery (SEI + CT)",
            "R0{0.02}-L0{1e-7}-p(R1{0.05},Q1{1e-3,0.85})-p(R2{0.2}-W1{0.1},Q2{5e-2,0.8})",
            "Ohmic + inductive leads, SEI film, and charge-transfer with solid-state diffusion.",
            "Batteries",
            &["battery", "li-ion", "sei", "milliohm"],
        ),
        item(
            "supercapacitor",
            "Supercapacitor (Porous)",
            "R0{0.05}-p(R1{1000},C1{0.5})-Wo1{0.2,0.5}",
            "Low-ESR porous carbon electrode with self-discharge leakage and finite diffusion.",
            "Batteries",
            &["supercapacitor", "porous", "esr"],
        ),
        item(
            "three-time-constant",
            "Three-Time-Constant Voigt",
            "R0{5}-p(R1{50},C1{1e-6})-p(R2{200},C2{1e-5})-p(R3{800},C3{1e-4})",
            "Three decoupled RC relaxation stages spanning microsecond to millisecond regimes.",
            "Multi-Time-Constant",
            &["voigt", "3rc", "relaxation"],
        ),
    ]
}

fn item(id: &str, name: &str, dsl: &str, description: &str, category: &str, tags: &[&str]) -> CircuitCatalogItem {
    CircuitCatalogItem {
        id: id.to_owned(),
        name: name.to_owned(),
        dsl: dsl.to_owned(),
        description: description.to_owned(),
        category: category.to_owned(),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
    }
}

/// Filter `items` by query string and optional category.
pub fn filter_catalog<'a>(items: &'a [CircuitCatalogItem], filter: &CatalogFilter) -> Vec<&'a CircuitCatalogItem> {
    let q = filter.query.trim().to_ascii_lowercase();
    let cat = filter.category.as_deref().map(str::trim).filter(|s| !s.is_empty());

    items
        .iter()
        .filter(|item| {
            if let Some(expected_cat) = cat
                && !item.category.eq_ignore_ascii_case(expected_cat)
            {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            item.name.to_ascii_lowercase().contains(&q)
                || item.dsl.to_ascii_lowercase().contains(&q)
                || item.description.to_ascii_lowercase().contains(&q)
                || item.category.to_ascii_lowercase().contains(&q)
                || item.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q))
        })
        .collect()
}

/// Distinct sorted category names present in `items`.
pub fn catalog_categories(items: &[CircuitCatalogItem]) -> Vec<String> {
    let mut cats: Vec<String> = Vec::new();
    for item in items {
        if !cats.iter().any(|c| c == &item.category) {
            cats.push(item.category.clone());
        }
    }
    cats.sort();
    cats
}

/// Validate a DSL string for a grid row.
pub fn grid_row_status(dsl: &str, strict: bool) -> GridRowStatus {
    let Ok(ast) = parse_boukamp(dsl) else {
        return GridRowStatus {
            parse_error: true,
            has_errors: true,
            has_warnings: false,
        };
    };
    let result = validate_with(
        &ast,
        ValidateOptions {
            strict,
            ..ValidateOptions::default()
        },
    );
    GridRowStatus {
        parse_error: false,
        has_errors: result.has_errors,
        has_warnings: result.has_warnings,
    }
}

/// Short parameter summary string for a [`CircuitGridRow`].
pub fn grid_params_summary(row: &CircuitGridRow) -> String {
    let Ok(ast) = parse_boukamp(&row.dsl) else {
        return "—".to_owned();
    };
    format_ast_params_summary(&ast)
}

fn format_ast_params_summary(ast: &CircuitNode) -> String {
    let mut parts = Vec::new();
    for elem in ast.elements() {
        let Some(vals) = &elem.params else {
            continue;
        };
        if vals.is_empty() {
            continue;
        }
        let formatted: Vec<String> = vals
            .iter()
            .enumerate()
            .map(|(i, &v)| format_param_with_unit(v, &param_unit_spec(elem.kind, i)))
            .collect();
        parts.push(format!("{}: {}", elem.name(), formatted.join(", ")));
    }
    if parts.is_empty() {
        "(topology only)".to_owned()
    } else {
        parts.join(" · ")
    }
}
