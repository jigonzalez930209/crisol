//! The services apps use are reachable through the `crisol` facade.

#![cfg(all(feature = "settings", feature = "i18n", feature = "dialogs", feature = "svg-tree"))]

#[test]
fn services_are_reachable_through_crisol() {
    let _ = crisol::core::docpath::resolve;
    let _ = crisol::core::storage::write_document;
    let _ = crisol::core::locale::catalog::Catalogs::new;
    let _ = crisol::core::settings::Location::Auto;
    let _ = crisol::dialogs::FileDialog::open;
    let _ = crisol::svg::tree::parse;
}
