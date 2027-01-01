mod ai_client;
mod cli;
mod commands;
mod config;

use anyhow::Result;

#[tokio::main]
async fn main() -> Result<()> {
    cli::run().await
}
