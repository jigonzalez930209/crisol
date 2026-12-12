use super::*;
use crisol_core::data::Column;

fn data() -> Dataset {
    Dataset::from_columns([
        Column::floats("v", vec![0.4, 0.1, 0.3]),
        Column::text("name", ["b", "a", "c"]),
    ])
}

#[test]
fn sorts_filters_and_copies() {
    let data = data();
    let mut state = DataGridState {
        sort: Some((0, SortDirection::Ascending)),
        ..DataGridState::default()
    };
    assert_eq!(state.visible_rows(&data).expect("rows"), [1, 2, 0]);
    state.query = "v > 0.2".to_owned();
    assert_eq!(state.visible_rows(&data).expect("rows"), [2, 0]);
    state.search = "c".to_owned();
    assert_eq!(state.visible_rows(&data).expect("rows"), [2]);
    state.search.clear();
    let tsv = state.copy_tsv(&data);
    assert!(tsv.starts_with("v\tname\n"));
    assert!(tsv.contains("0.3\tc"));
}

#[test]
fn hidden_columns_are_not_copied() {
    let data = data();
    let mut state = DataGridState::default();
    state.hidden.insert(1);
    let markdown = state.copy_markdown(&data);
    assert!(!markdown.contains("name"));
    assert!(markdown.contains("0.4"));
}

#[test]
fn a_bar_selection_copies_only_selected_rows() {
    let data = data();
    let mut state = DataGridState::default();
    state.selected_rows.insert(1);
    assert!(state.copy_tsv(&data).contains("0.1\ta"));
    assert!(!state.copy_tsv(&data).contains("0.4\tb"));
}

#[test]
fn copied_text_is_neutralized_for_spreadsheets_and_markdown() {
    let data = Dataset::from_columns([
        Column::text("h|x", ["=1+1", "a\tb"]),
        Column::text("plain", ["-cmd", "line\nbreak"]),
    ]);
    let state = DataGridState::default();
    let tsv = state.copy_tsv(&data);
    let markdown = state.copy_markdown(&data);
    assert!(tsv.contains("'=1+1"), "{tsv}");
    assert!(tsv.contains("' -cmd") || tsv.contains("'-cmd"), "{tsv}");
    assert!(!tsv.contains("a\tb"), "{tsv}");
    assert!(markdown.contains("h\\|x"), "{markdown}");
    assert!(markdown.contains("'=1+1"), "{markdown}");
    assert!(!markdown.contains("line\nbreak"), "{markdown}");
}

#[cfg(feature = "serde")]
#[test]
fn json_copy_is_an_array_of_objects() {
    let data = data();
    let state = DataGridState::default();
    let json = state.copy_json(&data).expect("json");
    assert!(json.contains("\"v\": 0.4"));
    assert!(json.contains("\"name\": \"b\""));
}

#[test]
fn numbers_stay_sorted_around_nan() {
    let values: Vec<f64> = (0..300)
        .map(|index| {
            if index % 3 == 0 {
                f64::NAN
            } else {
                f64::from(index * 7919 % 300)
            }
        })
        .collect();
    let data = crisol_core::data::Dataset::from_columns([crisol_core::data::Column::floats("v", values)]);
    let state = DataGridState {
        sort: Some((0, SortDirection::Ascending)),
        ..DataGridState::default()
    };
    let sorted: Vec<f64> = state
        .visible_rows(&data)
        .expect("rows")
        .into_iter()
        .filter_map(|row| match data.cell(row, 0) {
            crisol_core::data::CellValue::Float(value) => Some(value),
            _ => None,
        })
        .collect();
    let numbers = sorted.iter().take_while(|value| !value.is_nan()).count();
    assert!(sorted.iter().skip(numbers).all(|value| value.is_nan()));
    assert!(sorted.windows(2).take(numbers - 1).all(|pair| pair[0] <= pair[1]));
}
