//! Spec seeding and source timestamps. These do not depend on egui.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::SystemTime;

use serde_json::Value;

use crate::spec::WidgetSpec;

pub(super) fn seed_widgets(
    widgets: &[WidgetSpec],
    values: &mut BTreeMap<String, Value>,
    tabs: &mut BTreeMap<String, usize>,
) {
    for widget in widgets {
        match widget {
            WidgetSpec::TextField { id, value, .. } => {
                values.insert(id.clone(), Value::String(value.clone()));
            }
            WidgetSpec::Checkbox { id, checked, .. } => {
                values.insert(id.clone(), Value::Bool(*checked));
            }
            WidgetSpec::Switch { id, on, .. } => {
                values.insert(id.clone(), Value::Bool(*on));
            }
            WidgetSpec::Select { id, selected, .. } => {
                values.insert(id.clone(), Value::from(*selected));
            }
            WidgetSpec::Slider { id, value, .. } => {
                values.insert(id.clone(), Value::from(*value));
            }
            WidgetSpec::Tabs { id, active, .. } => {
                tabs.insert(id.clone(), *active);
                if let WidgetSpec::Tabs { children, .. } = widget {
                    for child in children.iter().flatten() {
                        seed_widgets(std::slice::from_ref(child), values, tabs);
                    }
                }
            }
            WidgetSpec::Row { children, .. }
            | WidgetSpec::Column { children, .. }
            | WidgetSpec::Card { children, .. } => seed_widgets(children, values, tabs),
            _ => {}
        }
    }
}

pub(super) fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|metadata| metadata.modified()).ok()
}
