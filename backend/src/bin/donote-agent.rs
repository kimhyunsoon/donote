use std::path::PathBuf;

use donote_backend::agent::{Options, serve};
use donote_backend::core::config as c;

const PORT: u16 = 4448;

fn main() {
    c::init_log();
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[tokio::main]
async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let get = |k: &str, fallback: &str| c::env_nonempty(k).unwrap_or_else(|| fallback.into());
    let options = Options {
        port: c::port(PORT),
        token: c::env_nonempty("AGENT_TOKEN").ok_or("AGENT_TOKEN is required")?,
        bin: PathBuf::from(get("CLAUDE_BIN", "claude")),
        work: PathBuf::from(get("WORK_DIR", "/work")),
        rules: PathBuf::from(get("RULES_FILE", "/app/rules.md")),
        model: get("DONOTE_MODEL", "sonnet"),
        seconds: get("RUN_SECONDS", "660").parse()?,
    };
    serve(options, stop()).await?;
    Ok(())
}

async fn stop() {
    use tokio::signal::unix::{SignalKind, signal};
    let (Ok(mut term), Ok(mut int)) = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    ) else {
        return;
    };
    tokio::select! { _ = term.recv() => {}, _ = int.recv() => {} }
}
