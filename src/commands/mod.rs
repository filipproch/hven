use crate::{
    cli::{Cli, Command, EnvCommand},
    errors::CliError,
};

pub fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Init => init::execute(),
        Command::Env(env) => match env.command {
            EnvCommand::List => env::list(),
            EnvCommand::Create(args) => env::create(args.name),
            EnvCommand::Delete(args) => env::delete(args.name),
            EnvCommand::Rename(args) => env::rename(args.old, args.new),
        },
        Command::List(args) => vars::list(args.env),
        Command::Show(args) => vars::show(args.env, args.reveal),
        Command::Set(args) => vars::set(args.env, args.key, args.value),
        Command::Unset(args) => vars::unset(args.env, args.key),
        Command::Run(args) => run::execute(args.env, args.program, args.args),
    }
}

mod env;
mod init;
mod run;
mod vars;
