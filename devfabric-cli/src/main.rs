mod ai_client;
mod cli;
mod commands;
mod config;

use anyhow::Result;

fn main() -> Result<()> {
    cli::run()
}
