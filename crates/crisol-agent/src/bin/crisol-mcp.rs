//! MCP stdio server for a host spec.

use std::process::ExitCode;

use crisol_agent::{McpServer, Permissions};
use crisol_host::{Host, WidgetSpec};

fn destructive_buttons(widgets: &[WidgetSpec], ids: &mut Vec<String>) {
    for widget in widgets {
        match widget {
            WidgetSpec::Button { id, variant, .. } if variant.eq_ignore_ascii_case("destructive") => {
                ids.push(id.clone());
            }
            WidgetSpec::Row { children, .. }
            | WidgetSpec::Column { children, .. }
            | WidgetSpec::Card { children, .. } => destructive_buttons(children, ids),
            WidgetSpec::Tabs { children, .. } => {
                for group in children {
                    destructive_buttons(group, ids);
                }
            }
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let mut spec = None;
    let mut read_only = true;
    let mut allow = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--spec" => spec = args.next(),
            "--read-only" => read_only = true,
            "--read-write" => read_only = false,
            "--allow" => allow.push(args.next().unwrap_or_default()),
            "--help" | "-h" => {
                println!(
                    "crisol-mcp --spec app.json [--read-only|--read-write] [--allow id]...\n\
                     \nRead-only is the default. The server speaks MCP JSON-RPC on stdio.\n\
                     Destructive commands need CRISOL_CONFIRM_FILE (or the legacy CRISOL_CONFIRM);\n\
                     without it they are refused."
                );
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("unknown argument `{other}`");
                return ExitCode::FAILURE;
            }
        }
    }
    let Some(spec) = spec else {
        eprintln!("--spec <path> is required");
        return ExitCode::FAILURE;
    };
    let host = match Host::load(&spec) {
        Ok(host) => host,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut permissions = Permissions::default();
    permissions.read_only = read_only;
    if !allow.is_empty() {
        permissions = permissions.allow_commands(allow);
    }
    if !read_only {
        let mut sensitive = host
            .spec()
            .commands
            .iter()
            .filter(|command| command.category.eq_ignore_ascii_case("destructive"))
            .map(|command| command.id.clone())
            .collect::<Vec<_>>();
        // A destructive button is not a `CommandSpec`; omitting it let the agent invoke
        // the same handler with no confirmation.
        destructive_buttons(&host.spec().widgets, &mut sensitive);
        // Prefer a file: environment variables are visible to other processes and
        // often end up in crash reports. `CRISOL_CONFIRM` remains as a fallback.
        let token = std::env::var("CRISOL_CONFIRM_FILE")
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|token| token.trim().to_owned())
            .filter(|token| !token.is_empty())
            .or_else(|| std::env::var("CRISOL_CONFIRM").ok());
        permissions = match token {
            Some(token) => permissions.confirm(sensitive, token),
            None => permissions.require_confirmation(sensitive),
        };
    }
    match McpServer::new(host).with_permissions(permissions).serve_stdio() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
