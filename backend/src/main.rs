use donote_backend::bootstrap;
use donote_backend::config::{CONFIG, HOST};
use donote_backend::core::config;
use donote_backend::server;

#[tokio::main]
async fn main() {
    config::init_log();
    if let Err(e) = run().await {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let app = bootstrap::app().await?;
    server::serve(app, HOST, CONFIG.port).await?;
    Ok(())
}
