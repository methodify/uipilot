//! `uipilot-mcp`: MCP server (stdio) bridging an MCP host to a running
//! egui app's control channel.
//!
//! Usage:
//! ```text
//! uipilot-mcp --socket /tmp/myapp.agent.sock [--token TOKEN]   # Linux/macOS
//! uipilot-mcp --pipe myapp.agent [--token TOKEN]               # Windows (or anywhere)
//! ```
//! Env fallbacks: `UIPILOT_SOCKET`, `UIPILOT_PIPE`, `UIPILOT_TOKEN`.

use std::path::PathBuf;

use uipilot::AppConnection;

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Stderr)
        .init();

    let mut socket: Option<PathBuf> = std::env::var_os("UIPILOT_SOCKET").map(Into::into);
    let mut pipe: Option<String> = std::env::var("UIPILOT_PIPE").ok();
    let mut token: Option<String> = std::env::var("UIPILOT_TOKEN").ok();

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--socket" => socket = args.next().map(Into::into),
            "--pipe" => pipe = args.next(),
            "--token" => token = args.next(),
            "--help" | "-h" => {
                eprintln!(
                    "uipilot-mcp: MCP stdio server for uipilot apps (egui or GPUI)\n\n\
                     Usage: uipilot-mcp --socket <PATH> | --pipe <NAME> [--token <TOKEN>]\n\
                     \x20 --socket  Unix domain socket path (Linux/macOS)\n\
                     \x20 --pipe    local socket name / Windows named pipe (Transport::Pipe)\n\
                     Env:   UIPILOT_SOCKET, UIPILOT_PIPE, UIPILOT_TOKEN"
                );
                return;
            }
            other => {
                eprintln!("unknown argument: {other} (see --help)");
                std::process::exit(2);
            }
        }
    }

    let endpoint = match uipilot::resolve_endpoint(socket, pipe) {
        Ok(e) => e,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };

    let mut conn = AppConnection::from_endpoint(endpoint, token);
    let stdin = std::io::stdin().lock();
    let stdout = std::io::stdout().lock();
    uipilot::serve(&mut conn, stdin, stdout);
}
