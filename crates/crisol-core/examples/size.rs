//! A minimal wasm binary that links the core with its default features, so
//! `cargo xtask wasm --size-report` can measure the core alone (PLAT-06).

fn main() {
    let theme = crisol_core::theme::Theme::for_id(crisol_core::theme::ThemeId::GithubLight);
    let data = crisol_core::data::Dataset::from_columns([crisol_core::data::Column::ints("n", vec![1, 2, 3])]);
    println!(
        "{} {} {}",
        theme.background.to_hex(),
        data.row_count(),
        crisol_core::metrics::TITLE_HEIGHT
    );
}
