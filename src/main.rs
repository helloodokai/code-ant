use std::process::ExitCode;
use anyhow::Result;
use clap::Parser;
use futures::StreamExt;

mod cli;
mod config;
mod crawler;
mod engine;
mod error;
mod git;
mod models;
mod summary;
mod test_runner;
mod transformer;

#[tokio::main]
async fn main() -> ExitCode {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .try_init();

    let args = cli::Args::parse();
    match run(args).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("code-ant: error: {}", e);
            ExitCode::FAILURE
        }
    }
}

async fn run(args: cli::Args) -> Result<()> {
    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let mut signals = signal_hook_tokio::Signals::new([
        signal_hook::consts::SIGINT,
        signal_hook::consts::SIGTERM,
    ])?;

    tokio::spawn(async move {
        while let Some(_sig) = signals.next().await {
            let _ = shutdown_tx.send(true);
        }
    });

    let cfg = config::load_config()?;
    let mut engine = engine::Engine::new(args, cfg, shutdown_rx).await?;
    let result = engine.run().await;

    // Always clean up (e.g. rollback dirty working tree) regardless of success/failure/shutdown
    if let Err(e) = engine.cleanup() {
        eprintln!("code-ant: cleanup warning: {}", e);
    }

    match result {
        Ok(summary) => {
            summary.print();
            Ok(())
        }
        Err(e) => {
            tracing::error!("Run failed: {}", e);
            Err(e)
        }
    }
}
