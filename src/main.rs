//! Manages systemd user units that opt in through an `[X-Hearth]` section, and serves a dashboard
//! of them that reverse-proxies each one's web interface.

mod cli;
mod commands;
mod engine;
#[cfg(test)]
mod testing;
mod web;

use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    cli::run().await
}
