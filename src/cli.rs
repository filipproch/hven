use std::path::PathBuf;

use clap::{ArgAction, Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "hven", about = "Encrypted local environment manager", version)]
pub struct Cli {
    /// Override the default encrypted store path.
    #[arg(long, global = true, value_name = "PATH")]
    pub store_path: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Initialize Havenv data directories and encrypted store.
    Init(InitArgs),
    /// Unlock an environment for passwordless run usage.
    Unlock(UnlockArgs),
    /// Lock one environment or all unlocked environments.
    Lock(LockArgs),
    /// Show unlock-agent status.
    Status,
    /// Manage environment names.
    Env(EnvArgs),
    /// List keys in an environment.
    List(ListArgs),
    /// Show values in an environment.
    Show(ShowArgs),
    /// Set a value in an environment.
    Set(SetArgs),
    /// Remove a key from an environment.
    Unset(UnsetArgs),
    /// Run a program with a selected environment overlaid.
    Run(RunArgs),
    #[command(hide = true, name = "__agent-serve")]
    AgentServe,
}

#[derive(Debug, Args)]
pub struct EnvArgs {
    #[command(subcommand)]
    pub command: EnvCommand,
}

#[derive(Debug, Subcommand)]
pub enum EnvCommand {
    /// List available environment names.
    List,
    /// Create a new environment.
    Create(NameArgs),
    /// Delete an existing environment.
    Delete(DeleteArgs),
    /// Rename an environment.
    Rename(RenameArgs),
}

#[derive(Debug, Args)]
pub struct NameArgs {
    pub name: String,
}

#[derive(Debug, Args)]
pub struct RenameArgs {
    pub old: String,
    pub new: String,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    #[arg(long, action = ArgAction::SetTrue)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct DeleteArgs {
    pub name: String,
    #[arg(long, action = ArgAction::SetTrue)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct UnlockArgs {
    pub env: String,
    #[arg(long, value_name = "DURATION")]
    pub ttl: Option<String>,
}

#[derive(Debug, Args)]
pub struct LockArgs {
    pub env: Option<String>,
    #[arg(long, action = ArgAction::SetTrue, conflicts_with = "env")]
    pub all: bool,
}

#[derive(Debug, Args)]
pub struct ListArgs {
    pub env: String,
}

#[derive(Debug, Args)]
pub struct ShowArgs {
    pub env: String,
    #[arg(long, action = ArgAction::SetTrue)]
    pub reveal: bool,
}

#[derive(Debug, Args)]
pub struct SetArgs {
    pub env: String,
    pub key: String,
    #[arg(long, value_name = "VALUE")]
    pub value: Option<String>,
}

#[derive(Debug, Args)]
pub struct UnsetArgs {
    pub env: String,
    pub key: String,
}

#[derive(Debug, Args)]
pub struct RunArgs {
    pub env: String,
    pub program: String,
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    pub args: Vec<String>,
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::{Cli, Command, EnvCommand};

    #[test]
    fn parses_env_create() {
        let cli = Cli::try_parse_from(["hven", "env", "create", "work"]).unwrap();

        match cli.command {
            Command::Env(env) => match env.command {
                EnvCommand::Create(args) => assert_eq!(args.name, "work"),
                command => panic!("expected create command, got {command:?}"),
            },
            command => panic!("expected env command, got {command:?}"),
        }
    }

    #[test]
    fn parses_run_command_with_separator() {
        let cli = Cli::try_parse_from(["hven", "run", "work", "npm", "--", "install"]).unwrap();

        match cli.command {
            Command::Run(args) => {
                assert_eq!(args.env, "work");
                assert_eq!(args.program, "npm");
                assert_eq!(args.args, vec!["install"]);
            }
            command => panic!("expected run command, got {command:?}"),
        }
    }

    #[test]
    fn parses_init_force() {
        let cli = Cli::try_parse_from(["hven", "init", "--force"]).unwrap();

        match cli.command {
            Command::Init(args) => assert!(args.force),
            command => panic!("expected init command, got {command:?}"),
        }
    }

    #[test]
    fn parses_env_delete_yes() {
        let cli = Cli::try_parse_from(["hven", "env", "delete", "work", "--yes"]).unwrap();

        match cli.command {
            Command::Env(env) => match env.command {
                EnvCommand::Delete(args) => {
                    assert_eq!(args.name, "work");
                    assert!(args.yes);
                }
                command => panic!("expected delete command, got {command:?}"),
            },
            command => panic!("expected env command, got {command:?}"),
        }
    }

    #[test]
    fn parses_unlock_ttl() {
        let cli = Cli::try_parse_from(["hven", "unlock", "work", "--ttl", "15m"]).unwrap();

        match cli.command {
            Command::Unlock(args) => {
                assert_eq!(args.env, "work");
                assert_eq!(args.ttl.as_deref(), Some("15m"));
            }
            command => panic!("expected unlock command, got {command:?}"),
        }
    }

    #[test]
    fn parses_lock_all() {
        let cli = Cli::try_parse_from(["hven", "lock", "--all"]).unwrap();

        match cli.command {
            Command::Lock(args) => {
                assert!(args.all);
                assert!(args.env.is_none());
            }
            command => panic!("expected lock command, got {command:?}"),
        }
    }
}
