mod client;
mod cmd;
mod config;
mod handler;
mod recorder;
mod router;
mod server;

use clap::Parser;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();

    let cli = cmd::cli::Cli::parse();

    if let Err(e) = cmd::cli::execute(cli).await {
        tracing::error!(error = %e, "fatal error");
        std::process::exit(1);
    }
}
