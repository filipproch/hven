use crate::{
    agent::AgentPaths,
    cli::{Cli, Command, EnvCommand},
    errors::CliError,
    store::StorePaths,
};

pub enum CommandOutcome {
    Success,
    Exit(std::process::ExitCode),
}

pub fn execute(cli: Cli) -> Result<CommandOutcome, CliError> {
    let context = CommandContext::from_store_override(cli.store_path)?;

    match cli.command {
        Command::Init(args) => init::execute(&context, args.force),
        Command::Unlock(args) => agent::unlock(&context, args.env, args.ttl),
        Command::Lock(args) => agent::lock(&context, args.env, args.all),
        Command::Status => agent::status(&context),
        Command::Env(env) => match env.command {
            EnvCommand::List => env::list(&context),
            EnvCommand::Create(args) => env::create(&context, args.name),
            EnvCommand::Delete(args) => env::delete(&context, args.name, args.yes),
            EnvCommand::Rename(args) => env::rename(&context, args.old, args.new),
        },
        Command::List(args) => vars::list(&context, args.env),
        Command::Show(args) => vars::show(&context, args.env, args.reveal),
        Command::Set(args) => vars::set(&context, args.env, args.key, args.value),
        Command::Unset(args) => vars::unset(&context, args.env, args.key),
        Command::Run(args) => run::execute(&context, args.env, args.program, args.args),
        Command::AgentServe => agent::serve(&context),
    }
}

#[derive(Debug, Clone)]
pub struct CommandContext {
    pub paths: StorePaths,
    pub agent_paths: AgentPaths,
}

impl CommandContext {
    fn from_store_override(store_path: Option<std::path::PathBuf>) -> Result<Self, CliError> {
        let paths = match store_path {
            Some(path) => StorePaths::with_store_file(path)?,
            None => StorePaths::from_system()?,
        };
        let agent_paths = AgentPaths::from_system()?;

        Ok(Self { paths, agent_paths })
    }
}

mod agent;
mod env;
mod init;
pub mod run;
mod vars;
