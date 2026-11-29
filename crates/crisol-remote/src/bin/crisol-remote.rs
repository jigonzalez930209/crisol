//! Serve a HostSpec over WebSocket.

use std::process::ExitCode;

use crisol_remote::RemoteServer;

fn main() -> ExitCode {
    let mut spec = None;
    let mut addr = "127.0.0.1:31337".to_owned();
    let mut token = std::env::var("CRISOL_REMOTE_TOKEN").ok();
    let mut origins = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--spec" => spec = args.next(),
            "--addr" => addr = args.next().unwrap_or(addr),
            "--token" => token = args.next(),
            "--allow-origin" => {
                if let Some(origin) = args.next() {
                    origins.push(origin);
                }
            }
            "--help" | "-h" => {
                println!(
                    "crisol-remote --spec app.json [--addr 127.0.0.1:31337] [--token TOKEN] [--allow-origin ORIGIN]"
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
    let server = RemoteServer::load(&spec, &addr).map(|mut server| {
        if let Some(token) = token {
            server = server.with_token(token);
        }
        for origin in origins {
            server = server.allow_origin(origin);
        }
        server
    });
    match server.and_then(|server| server.serve()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
