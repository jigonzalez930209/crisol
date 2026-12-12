use super::*;
use crate::patch::Patch;
use serde_json::json;

#[test]
fn a_patch_keeps_what_the_user_typed_in_untouched_widgets() {
    let spec = r#"{"widgets":[{"kind":"text_field","id":"a","label":"A","hint":"","value":"x"},{"kind":"text_field","id":"b","label":"B","hint":"","value":"y"}]}"#;
    let mut host = Host::new(HostSpec::from_json(spec).expect("spec")).expect("host");
    host.values.insert("a".to_owned(), json!("typed"));
    host.values.insert("b".to_owned(), json!("typed"));
    host.apply(&Patch::Set {
        path: "/widgets/1/value".to_owned(),
        value: json!("patched"),
    })
    .expect("patch");
    assert_eq!(host.values["a"], json!("typed"));
    assert_eq!(host.values["b"], json!("patched"));
}

#[test]
fn a_queued_dataset_reaches_a_running_host() {
    let mut host = Host::new(HostSpec::default()).expect("host");
    host.actions().push(HostAction::SetDataset {
        name: "live".to_owned(),
        dataset: Dataset::from_columns([crisol_core::data::Column::ints("x", vec![1i64, 2])]),
    });
    let _ = host.apply_actions();
    assert_eq!(host.datasets.get("live").map(|dataset| dataset.row_count()), Some(2));
}
