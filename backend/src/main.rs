use donote_backend::bootstrap;
use donote_backend::config::{CONFIG, HOST};
use donote_backend::core::{app, config};

#[tokio::main]
async fn main() {
    config::init_log();
    if let Err(e) = run().await {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let a = bootstrap::app().await?;
    app::serve(a, HOST, CONFIG.port).await?;
    Ok(())
}
