use std::collections::HashSet;

use crisol_host::{HostSpec, Patch, WidgetSpec};

use crate::access::accessibility_tree;

/// Whether a button variant is drawn as destructive by the host.
fn is_destructive_variant(variant: &str) -> bool {
    variant.eq_ignore_ascii_case("destructive") || variant.eq_ignore_ascii_case("danger")
}

/// Every command id an agent must confirm before running: commands in the
/// `destructive` category and buttons drawn as destructive.
pub fn destructive_commands(spec: &HostSpec) -> Vec<String> {
    fn walk(widgets: &[WidgetSpec], ids: &mut Vec<String>) {
        for widget in widgets {
            match widget {
                WidgetSpec::Button { id, variant, .. } if is_destructive_variant(variant) => ids.push(id.clone()),
                WidgetSpec::Row { children, .. }
                | WidgetSpec::Column { children, .. }
                | WidgetSpec::Card { children, .. } => walk(children, ids),
                WidgetSpec::Tabs { children, .. } => {
                    for group in children {
                        walk(group, ids);
                    }
                }
                _ => {}
            }
        }
    }
    let mut ids: Vec<String> = spec
        .commands
        .iter()
        .filter(|command| command.category.eq_ignore_ascii_case("destructive"))
        .map(|command| command.id.clone())
        .collect();
    walk(&spec.widgets, &mut ids);
    ids
}

/// The identity of every widget that can emit an event, in tree order. Labels and layout
/// containers are left out so a patch may still add or remove plain content.
fn widget_identities(widgets: &[WidgetSpec], destructive: &[String], out: &mut Vec<String>) {
    for widget in widgets {
        match widget {
            WidgetSpec::Button { id, label, variant, .. } => {
                // What a destructive button says and how it looks is what warns the person
                // clicking it, so both are part of its identity.
                if is_destructive_variant(variant) || destructive.contains(id) {
                    out.push(format!("button {id:?} {label:?} {variant:?}"));
                } else {
                    out.push(format!("button {id:?}"));
                }
            }
            WidgetSpec::TextField { id, .. } => out.push(format!("text_field {id:?}")),
            WidgetSpec::Checkbox { id, .. } => out.push(format!("checkbox {id:?}")),
            WidgetSpec::Switch { id, .. } => out.push(format!("switch {id:?}")),
            WidgetSpec::Select { id, .. } => out.push(format!("select {id:?}")),
            WidgetSpec::Slider { id, .. } => out.push(format!("slider {id:?}")),
            WidgetSpec::Tree { id, .. } => out.push(format!("tree {id:?}")),
            WidgetSpec::DataGrid { id, .. } => out.push(format!("data_grid {id:?}")),
            WidgetSpec::Plot { id, .. } => out.push(format!("plot {id:?}")),
            WidgetSpec::Custom { widget, .. } => out.push(format!("custom {widget:?}")),
            WidgetSpec::Row { children, .. }
            | WidgetSpec::Column { children, .. }
            | WidgetSpec::Card { children, .. } => widget_identities(children, destructive, out),
            WidgetSpec::Tabs { id, tabs, children, .. } => {
                out.push(format!("tabs {id:?} {tabs:?}"));
                for group in children {
                    widget_identities(group, destructive, out);
                }
            }
            _ => {}
        }
    }
}

/// Everything an agent patch must leave as it was.
fn protected_parts(spec: &HostSpec) -> Result<(Vec<serde_json::Value>, Vec<String>), String> {
    let sections = [
        serde_json::to_value(&spec.commands),
        serde_json::to_value(&spec.menus),
        serde_json::to_value(&spec.dialogs),
        serde_json::to_value(&spec.layout),
        serde_json::to_value(&spec.status),
        serde_json::to_value(&spec.window),
        serde_json::to_value(&spec.explorer),
        serde_json::to_value(&spec.panels),
        serde_json::to_value(&spec.theme),
        serde_json::to_value(&spec.metadata),
    ]
    .into_iter()
    .collect::<Result<Vec<_>, _>>()
    .map_err(|error| error.to_string())?;
    let mut widgets = Vec::new();
    widget_identities(&spec.widgets, &destructive_commands(spec), &mut widgets);
    Ok((sections, widgets))
}

/// Refuse a patch by its effect: replacing a parent object reaches the same fields that a
/// forbidden path names.
pub(crate) fn check_patch_effect(before: &HostSpec, after: &HostSpec) -> Result<(), String> {
    if protected_parts(before)? == protected_parts(after)? {
        Ok(())
    } else {
        Err("the patch may not change commands, menus, ids, or destructive buttons".to_owned())
    }
}

pub(crate) fn declared_commands(spec: &HostSpec) -> HashSet<String> {
    let mut ids: HashSet<String> = spec.commands.iter().map(|command| command.id.clone()).collect();
    ids.extend(
        spec.menus
            .iter()
            .flat_map(|menu| menu.items.iter().filter_map(|item| item.command.clone())),
    );
    let mut nodes = vec![accessibility_tree(spec)];
    while let Some(level) = nodes.pop() {
        for node in level {
            if node.role == "button"
                && let Some(id) = node.id
            {
                ids.insert(id);
            }
            nodes.push(node.children);
        }
    }
    ids
}

pub(crate) fn disabled_commands(spec: &HostSpec) -> HashSet<String> {
    let mut ids = HashSet::new();
    for command in &spec.commands {
        if !command.enabled {
            ids.insert(command.id.clone());
        }
    }
    fn walk(widgets: &[WidgetSpec], ids: &mut HashSet<String>) {
        for widget in widgets {
            match widget {
                WidgetSpec::Button { id, enabled, .. } if !enabled => {
                    ids.insert(id.clone());
                }
                WidgetSpec::Row { children, .. }
                | WidgetSpec::Column { children, .. }
                | WidgetSpec::Card { children, .. } => walk(children, ids),
                WidgetSpec::Tabs { children, .. } => {
                    for group in children {
                        walk(group, ids);
                    }
                }
                _ => {}
            }
        }
    }
    walk(&spec.widgets, &mut ids);
    ids
}

pub(crate) fn patch_paths(patch: &Patch) -> Vec<&str> {
    match patch {
        Patch::Set { path, .. } | Patch::Replace { path, .. } | Patch::Remove { path } | Patch::Append { path, .. } => {
            vec![path]
        }
        Patch::Batch { patches } => patches.iter().flat_map(patch_paths).collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn patch_path_is_allowed(path: &str) -> bool {
    if path.is_empty() || path == "/" || path == "/widgets" {
        return false;
    }
    let protected = [
        "/commands",
        "/menus",
        "/dialogs",
        "/layout",
        "/status",
        "/window",
        "/explorer",
        "/panels",
        "/theme",
        "/metadata",
    ];
    if protected
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
    {
        return false;
    }
    let forbidden_leaf = ["/id", "/kind", "/command", "/children", "/tabs", "/widget"];
    !forbidden_leaf
        .iter()
        .any(|suffix| path.ends_with(suffix) || path.contains(&format!("{suffix}/")))
}
