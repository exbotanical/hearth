use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::commands::{self, Context};
use crate::engine::error::Error;
use crate::engine::systemd::dbus::Dbus;

#[derive(Debug, Parser)]
#[command(version, about)]
struct Cli {
    /// The configuration file, in place of hearth/config.toml in the configuration directory
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Prints each unit with its id, name, path, state, PID, port, and Enabled= setting
    List {
        /// Prints JSON in place of a table
        #[arg(long)]
        json: bool,
    },
    /// Enables and starts each unit set to Enabled=yes, and stops and disables each set to no
    Apply,
    /// Serves the dashboard and each unit's web interface on the listen address
    Serve,
}

/// Parses the arguments and runs the command. Errors print to standard error with their causes
/// and exit with status 1; usage errors exit with status 2.
pub async fn run() -> ExitCode {
    let cli = Cli::parse();
    match execute(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("hearth: {}", error.report());
            ExitCode::FAILURE
        }
    }
}

async fn execute(cli: Cli) -> Result<(), Error> {
    let context = Context::load(cli.config.as_deref())?;
    let systemd = Dbus::session().await?;
    let (mut out, mut err) = (io::stdout(), io::stderr());
    match cli.command {
        Command::List { json } => {
            commands::list::run(&context, &systemd, json, &mut out, &mut err).await
        }
        Command::Apply => commands::apply::run(&context, &systemd, &mut out, &mut err).await,
        Command::Serve => commands::serve::run(&context, systemd).await,
    }
}
