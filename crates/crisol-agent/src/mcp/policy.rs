use std::collections::HashSet;

use crisol_host::{HostSpec, Patch, WidgetSpec};

use crate::access::accessibility_tree;

pub(super) fn declared_commands(spec: &HostSpec) -> HashSet<String> {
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

pub(super) fn disabled_commands(spec: &HostSpec) -> HashSet<String> {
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

pub(super) fn patch_paths(patch: &Patch) -> Vec<&str> {
    match patch {
        Patch::Set { path, .. } | Patch::Replace { path, .. } | Patch::Remove { path } | Patch::Append { path, .. } => {
            vec![path]
        }
        Patch::Batch { patches } => patches.iter().flat_map(patch_paths).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn patch_path_is_allowed(path: &str) -> bool {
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
