use std::process::ExitCode;

use clap::Parser;

use havenv::{
    cli::Cli,
    commands::{self, CommandOutcome},
    errors::CliError,
};

fn main() -> ExitCode {
    match run() {
        Ok(CommandOutcome::Success) => ExitCode::SUCCESS,
        Ok(CommandOutcome::Exit(code)) => code,
        Err(error) => {
            eprintln!("{error}");
            error.exit_code()
        }
    }
}

fn run() -> Result<CommandOutcome, CliError> {
    let cli = Cli::parse();
    commands::execute(cli)
}
