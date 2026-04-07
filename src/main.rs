use std::process::ExitCode;

use clap::Parser;

use havenv::{cli::Cli, commands, errors::CliError};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            error.exit_code()
        }
    }
}

fn run() -> Result<(), CliError> {
    let cli = Cli::parse();
    commands::execute(cli)
}
