//! MCP, permissions, accessibility, and automation.

use crisol_agent::{
    Automation, AutomationStep, McpServer, Permissions, accessibility_tree, destructive_commands, find_node,
};
#[cfg(feature = "replay")]
use crisol_host::Patch;
use crisol_host::{CommandSpec, Host, HostSpec, SPEC_VERSION, WidgetSpec};
use serde_json::{Value, json};

fn spec() -> HostSpec {
    let mut save = CommandSpec::default();
    save.id = "save".to_owned();
    save.title = "Save".to_owned();
    save.category = "file".to_owned();
    save.shortcut = Some("Ctrl+S".to_owned());
    let mut delete = CommandSpec::default();
    delete.id = "delete".to_owned();
    delete.title = "Delete".to_owned();
    delete.category = "destructive".to_owned();
    let mut spec = HostSpec::default();
    spec.version = SPEC_VERSION;
    spec.commands = vec![save, delete];
    spec.widgets = vec![
        WidgetSpec::Label {
            text: "before".to_owned(),
            size: 13.0,
            tone: "default".to_owned(),
            strong: false,
        },
        WidgetSpec::Button {
            id: "save".to_owned(),
            label: "Save".to_owned(),
            variant: "primary".to_owned(),
            enabled: true,
        },
        WidgetSpec::TextField {
            id: "name".to_owned(),
            label: "Name".to_owned(),
            value: String::new(),
            hint: String::new(),
        },
    ];
    spec
}

fn call(server: &mut McpServer, id: u64, name: &str, arguments: Value) -> Value {
    server
        .handle(json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": arguments }
        }))
        .expect("response")
}

#[test]
fn initialize_and_list_tools() {
    let mut server = McpServer::new(Host::new(spec()).expect("host"));
    let initialized = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}))
        .expect("response");
    assert_eq!(initialized["result"]["serverInfo"]["name"], "crisol");
    let tools = server
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
        .expect("response");
    let names = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect::<Vec<_>>();
    assert!(names.contains(&"apply_patch"));
    assert!(names.contains(&"run_command"));
    assert!(names.contains(&"get_accessibility_tree"));
}

#[test]
fn read_only_denies_writes_and_logs_them() {
    let mut server = McpServer::new(Host::new(spec()).expect("host"));
    let response = call(
        &mut server,
        1,
        "apply_patch",
        json!({"patch":{"op":"set","path":"/widgets/0/text","value":"after"}}),
    );
    assert_eq!(response["result"]["isError"], true);
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .contains("read-only")
    );
    assert_eq!(server.host().json()["widgets"][0]["text"], "before");
    assert_eq!(server.activity().len(), 1);
    assert!(!server.activity()[0].allowed);
}

#[test]
fn writes_commands_and_confirmation_are_enforced() {
    let permissions = Permissions::read_write()
        .allow_commands(["save", "delete"])
        .confirm(["delete"], "token");
    let mut server = McpServer::new(Host::new(spec()).expect("host")).with_permissions(permissions);
    let patched = call(
        &mut server,
        1,
        "apply_patch",
        json!({"patch":{"op":"set","path":"/widgets/0/text","value":"after"}}),
    );
    assert_eq!(patched["result"]["isError"], false);
    assert_eq!(server.host().json()["widgets"][0]["text"], "after");

    let denied = call(&mut server, 2, "run_command", json!({"id":"unknown"}));
    assert_eq!(denied["result"]["isError"], true);
    let needs_confirmation = call(&mut server, 3, "run_command", json!({"id":"delete"}));
    assert_eq!(needs_confirmation["result"]["isError"], true);
    let confirmed = call(
        &mut server,
        4,
        "run_command",
        json!({"id":"delete","confirmation":"token"}),
    );
    assert_eq!(confirmed["result"]["isError"], false);
    assert!(server.activity().iter().all(|entry| entry.sequence > 0));
}

#[test]
fn a_destructive_command_without_a_configured_token_is_refused() {
    let permissions = Permissions::read_write()
        .allow_commands(["delete"])
        .require_confirmation(["delete"]);
    let mut server = McpServer::new(Host::new(spec()).expect("host")).with_permissions(permissions);
    let denied = call(&mut server, 1, "run_command", json!({"id":"delete"}));
    assert_eq!(denied["result"]["isError"], true);
    let text = denied["result"]["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("needs confirmation"), "{text}");
    let guessed = call(
        &mut server,
        2,
        "run_command",
        json!({"id":"delete","confirmation":"anything"}),
    );
    assert_eq!(guessed["result"]["isError"], true);
}

#[test]
fn a_screenshot_provider_is_exposed() {
    let mut server =
        McpServer::new(Host::new(spec()).expect("host")).with_screenshot(|_host| Ok(vec![137, 80, 78, 71]));
    let response = call(&mut server, 1, "get_screenshot", json!({}));
    assert_eq!(response["result"]["isError"], false);
    assert!(
        response["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .starts_with("data:image/png;base64,")
    );
    let mut bare = McpServer::new(Host::new(spec()).expect("host"));
    let response = call(&mut bare, 2, "get_screenshot", json!({}));
    assert_eq!(response["result"]["isError"], true);
}

#[test]
fn accessibility_tree_has_roles_and_names() {
    let tree = accessibility_tree(&spec());
    let button = find_node(&tree, "Save", Some("button")).expect("button");
    assert_eq!(button.id.as_deref(), Some("save"));
    let field = find_node(&tree, "Name", Some("text_field")).expect("field");
    assert_eq!(field.id.as_deref(), Some("name"));
}

#[test]
fn automation_records_commands_from_the_journal() {
    use crisol_core::state::CommandJournal;

    let mut journal = CommandJournal::default();
    journal.append("save");
    journal.append("refresh");
    let flow = Automation::from_journal(&journal);
    assert_eq!(flow.steps.len(), 2);
    assert_eq!(flow.steps[0], AutomationStep::Command { id: "save".to_owned() });
}

#[cfg(feature = "replay")]
#[test]
fn automation_replays_commands_and_patches() {
    let automation = Automation {
        steps: vec![
            AutomationStep::Command { id: "save".to_owned() },
            AutomationStep::Patch {
                patch: Patch::Set {
                    path: "/widgets/0/text".to_owned(),
                    value: json!("replayed"),
                },
            },
        ],
    };
    let mut host = Host::new(spec()).expect("host");
    let events = automation
        .replay(&mut host, &Permissions::read_write())
        .expect("replay");
    assert!(events.iter().any(|event| format!("{event:?}").contains("save")));
    assert_eq!(host.json()["widgets"][0]["text"], "replayed");
}

#[test]
fn an_oversized_stdio_line_is_rejected_without_buffering_it_all() {
    let mut line = vec![b'x'; 4 * 1024 * 1024 + 2];
    line.push(b'\n');
    let mut output = Vec::new();
    McpServer::new(Host::new(spec()).expect("host"))
        .serve_reader(std::io::Cursor::new(line), &mut output)
        .expect("serve");
    let text = String::from_utf8(output).expect("utf8");
    assert!(text.contains("-32600"), "{text}");
    assert!(text.contains("request line is too large"), "{text}");
}

#[test]
fn apply_patch_cannot_rewrite_commands_or_button_ids() {
    let mut server = McpServer::new(Host::new(spec()).expect("host")).with_permissions(Permissions::read_write());
    for patch in [
        json!({"op":"set","path":"/commands","value":[]}),
        json!({"op":"set","path":"/widgets/1/id","value":"delete"}),
        json!({"op":"append","path":"/widgets","values":[]}),
    ] {
        let response = call(&mut server, 1, "apply_patch", json!({"patch": patch}));
        assert_eq!(response["result"]["isError"], true, "{response}");
    }
    assert!(server.host().json()["window"].is_object());
}

#[cfg(feature = "replay")]
#[test]
fn replay_obeys_read_only_and_the_command_allow_list() {
    let mut host = Host::new(spec()).expect("host");
    let mut flow = Automation::new();
    flow.command("save");
    assert!(flow.replay(&mut host, &Permissions::default()).is_err());
    let denied = Permissions::read_write().allow_commands(["delete"]);
    assert!(flow.replay(&mut host, &denied).is_err());
    let allowed = Permissions::read_write().allow_commands(["save"]);
    assert!(flow.replay(&mut host, &allowed).is_ok());
}

#[test]
fn duplicate_accessible_names_do_not_overwrite_each_other() {
    let mut spec = spec();
    spec.widgets.push(WidgetSpec::Label {
        text: "save".to_owned(),
        size: 13.0,
        tone: "default".to_owned(),
        strong: false,
    });
    let host = Host::new(spec).expect("host");
    let map = crisol_agent::mcp::names(&accessibility_tree(host.spec()));
    assert_eq!(map.get("Save"), Some(&"save".to_owned()));
}

#[test]
fn a_disabled_button_command_is_denied() {
    let mut spec = spec();
    spec.widgets.push(WidgetSpec::Button {
        id: "delete".to_owned(),
        label: "Delete".to_owned(),
        variant: "destructive".to_owned(),
        enabled: false,
    });
    let mut server = McpServer::new(Host::new(spec).expect("host")).with_permissions(Permissions::read_write());
    let response = call(&mut server, 1, "run_command", json!({"id":"delete"}));
    assert_eq!(response["result"]["isError"], true, "{response}");
}

fn button(id: &str, label: &str, variant: &str) -> WidgetSpec {
    WidgetSpec::Button {
        id: id.to_owned(),
        label: label.to_owned(),
        variant: variant.to_owned(),
        enabled: true,
    }
}

#[test]
fn a_danger_button_needs_confirmation_like_a_destructive_one() {
    let mut spec = spec();
    spec.widgets.push(button("wipe", "Wipe", "danger"));
    spec.widgets.push(WidgetSpec::Card {
        title: String::new(),
        children: vec![button("drop", "Drop", "Destructive")],
    });
    let sensitive = destructive_commands(&spec);
    for id in ["delete", "wipe", "drop"] {
        assert!(sensitive.iter().any(|found| found == id), "{id} in {sensitive:?}");
    }
    assert!(!sensitive.iter().any(|found| found == "save"));
}

#[test]
fn apply_patch_cannot_reach_protected_fields_through_a_parent() {
    let mut base = spec();
    base.widgets.push(button("delete", "Delete", "danger"));
    let mut server = McpServer::new(Host::new(base).expect("host")).with_permissions(Permissions::read_write());
    let widget = |id: &str, label: &str, variant: &str| json!({"kind":"button","id":id,"label":label,"variant":variant,"enabled":true});
    for patch in [
        // A new id through the whole widget.
        json!({"op":"set","path":"/widgets/1","value":widget("delete", "Save", "primary")}),
        // A destructive button relabelled or restyled, by parent or by leaf.
        json!({"op":"set","path":"/widgets/3","value":widget("delete", "Help", "danger")}),
        json!({"op":"set","path":"/widgets/3/label","value":"Help"}),
        json!({"op":"set","path":"/widgets/3/variant","value":"primary"}),
        // A button replaced by content that hides another one.
        json!({"op":"set","path":"/widgets/0","value":widget("delete", "Help", "primary")}),
    ] {
        let response = call(&mut server, 1, "apply_patch", json!({"patch": patch}));
        assert_eq!(response["result"]["isError"], true, "{patch}: {response}");
    }
    // Ordinary edits still work, including replacing a whole label.
    for patch in [
        json!({"op":"set","path":"/widgets/0","value":{"kind":"label","text":"new","size":13.0,"tone":"default","strong":false}}),
        json!({"op":"set","path":"/widgets/1/label","value":"Save now"}),
    ] {
        let response = call(&mut server, 2, "apply_patch", json!({"patch": patch}));
        assert_eq!(response["result"]["isError"], false, "{patch}: {response}");
    }
}

#[cfg(feature = "replay")]
#[test]
fn replay_refuses_disabled_and_undeclared_commands_and_protected_patches() {
    let mut spec = spec();
    spec.commands[0].enabled = false;
    let mut host = Host::new(spec).expect("host");
    let permissions = Permissions::read_write();
    for id in ["save", "unknown"] {
        let mut flow = Automation::new();
        flow.command(id);
        assert!(flow.replay(&mut host, &permissions).is_err(), "{id}");
    }
    let mut flow = Automation::new();
    flow.patch(Patch::Set {
        path: "/widgets/1/id".to_owned(),
        value: json!("delete"),
    });
    assert!(flow.replay(&mut host, &permissions).is_err());
}

#[test]
fn ping_is_answered() {
    let mut server = McpServer::new(Host::new(spec()).expect("host"));
    let response = server
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"ping"}))
        .expect("response");
    assert_eq!(response["result"], json!({}));
}
