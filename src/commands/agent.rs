use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use humantime::parse_duration;
use rpassword::prompt_password;

use crate::{
    agent::{
        AgentRequest, AgentResponse, AgentState, StoreSnapshot, bind_listener, send_request,
        serve_forever,
    },
    commands::{CommandContext, CommandOutcome},
    errors::CliError,
    store::load_store,
};

pub fn unlock(
    context: &CommandContext,
    env: String,
    ttl: Option<String>,
) -> Result<CommandOutcome, CliError> {
    let password = prompt_password("Password: ").map_err(prompt_error)?;
    let store = load_store(&context.paths, &password)?;
    let selected = store
        .environments
        .get(&env)
        .ok_or_else(|| CliError::EnvironmentNotFound(env.clone()))?;
    let ttl_seconds = parse_ttl(ttl.as_deref())?;
    let store_snapshot = StoreSnapshot::from_path(&context.paths.store_file)?;

    ensure_agent_running(context)?;
    let response = send_request(
        &context.agent_paths.socket_path,
        &AgentRequest::Unlock {
            store_key: store_key(&context.paths.store_file)?,
            env,
            vars: selected.vars.clone(),
            ttl_seconds,
            store_snapshot,
        },
    )?;
    expect_ok(response)?;
    Ok(CommandOutcome::Success)
}

pub fn lock(
    context: &CommandContext,
    env: Option<String>,
    all: bool,
) -> Result<CommandOutcome, CliError> {
    if !all && env.is_none() {
        return Err(CliError::Usage(
            "pass an environment name or --all".to_string(),
        ));
    }

    let response = match send_request(
        &context.agent_paths.socket_path,
        &if all {
            AgentRequest::LockAll
        } else {
            AgentRequest::LockEnv {
                store_key: store_key(&context.paths.store_file)?,
                env: env.expect("env checked above"),
            }
        },
    ) {
        Ok(response) => response,
        Err(CliError::UnlockAgentConnectionFailed) if all => return Ok(CommandOutcome::Success),
        Err(error) => return Err(error),
    };

    expect_ok(response)?;
    Ok(CommandOutcome::Success)
}

pub fn status(context: &CommandContext) -> Result<CommandOutcome, CliError> {
    match send_request(
        &context.agent_paths.socket_path,
        &AgentRequest::Status {
            store_key: store_key(&context.paths.store_file)?,
        },
    ) {
        Ok(AgentResponse::Status { unlocked_envs }) => {
            if unlocked_envs.is_empty() {
                println!("agent: running");
                println!("unlocked environments: none");
            } else {
                println!("agent: running");
                for unlocked in unlocked_envs {
                    let remaining = unlocked.expires_at_unix_seconds
                        - time::OffsetDateTime::now_utc().unix_timestamp();
                    println!("{} (expires in {}s)", unlocked.env, remaining.max(0));
                }
            }
        }
        Ok(response) => expect_ok(response)?,
        Err(CliError::UnlockAgentConnectionFailed | CliError::UnlockAgentUnavailable) => {
            println!("agent: not running");
        }
        Err(error) => return Err(error),
    }

    Ok(CommandOutcome::Success)
}

pub(crate) fn get_unlocked_env_for_run(
    context: &CommandContext,
    env: &str,
) -> Result<Option<BTreeMap<String, String>>, CliError> {
    let store_key = store_key(&context.paths.store_file)?;
    let store_snapshot = match StoreSnapshot::from_path(&context.paths.store_file) {
        Ok(snapshot) => snapshot,
        Err(_) => return Ok(None),
    };

    match send_request(
        &context.agent_paths.socket_path,
        &AgentRequest::GetEnvForRun {
            store_key,
            env: env.to_string(),
            store_snapshot,
        },
    ) {
        Ok(AgentResponse::EnvVars { vars, .. }) => Ok(Some(vars)),
        Ok(AgentResponse::Error { message })
            if message == CliError::EnvironmentNotUnlocked(env.to_string()).to_string()
                || message == CliError::UnlockInvalidated(env.to_string()).to_string()
                || message == CliError::UnlockExpired(env.to_string()).to_string() =>
        {
            Ok(None)
        }
        Ok(AgentResponse::Error { message }) => Err(CliError::Usage(message)),
        Ok(AgentResponse::Ok | AgentResponse::Status { .. }) => Err(CliError::Validation(
            "unexpected agent response".to_string(),
        )),
        Err(CliError::UnlockAgentConnectionFailed | CliError::UnlockAgentUnavailable) => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn serve(context: &CommandContext) -> Result<CommandOutcome, CliError> {
    let listener = bind_listener(&context.agent_paths)?;
    serve_forever(listener, Arc::new(Mutex::new(AgentState::default())))?;
    Ok(CommandOutcome::Success)
}

fn ensure_agent_running(context: &CommandContext) -> Result<(), CliError> {
    if send_request(
        &context.agent_paths.socket_path,
        &AgentRequest::Status {
            store_key: store_key(&context.paths.store_file)?,
        },
    )
    .is_ok()
    {
        return Ok(());
    }

    let current_exe = std::env::current_exe()?;
    let mut command = Command::new(current_exe);
    command.arg("__agent-serve");
    command.stdin(Stdio::null());
    command.stdout(Stdio::null());
    command.stderr(Stdio::null());
    command.spawn()?;

    for _ in 0..40 {
        if send_request(
            &context.agent_paths.socket_path,
            &AgentRequest::Status {
                store_key: store_key(&context.paths.store_file)?,
            },
        )
        .is_ok()
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(50));
    }

    Err(CliError::UnlockAgentUnavailable)
}

pub(crate) fn store_key(path: &Path) -> Result<String, CliError> {
    Ok(normalize_store_path(path)?.display().to_string())
}

fn normalize_store_path(path: &Path) -> Result<PathBuf, CliError> {
    if path.exists() {
        return Ok(path.canonicalize()?);
    }

    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(std::env::current_dir()?.join(path))
    }
}

fn parse_ttl(ttl: Option<&str>) -> Result<u64, CliError> {
    match ttl {
        Some(value) => parse_duration(value)
            .map(|duration| duration.as_secs())
            .map_err(|_| CliError::Usage(format!("invalid duration '{value}'"))),
        None => Ok(15 * 60),
    }
}

fn expect_ok(response: AgentResponse) -> Result<(), CliError> {
    match response {
        AgentResponse::Ok => Ok(()),
        AgentResponse::Error { message } => Err(CliError::Usage(message)),
        AgentResponse::Status { .. } | AgentResponse::EnvVars { .. } => Err(CliError::Validation(
            "unexpected agent response".to_string(),
        )),
    }
}

fn prompt_error(error: std::io::Error) -> CliError {
    CliError::CommandExecution {
        program: "password prompt".to_string(),
        message: error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use crate::{agent::AgentPaths, commands::CommandContext, store::StorePaths};

    use super::{get_unlocked_env_for_run, parse_ttl, store_key};

    #[test]
    fn parses_human_ttl() {
        assert_eq!(parse_ttl(Some("15m")).unwrap(), 900);
    }

    #[test]
    fn store_key_is_absolute_for_relative_paths() {
        let key = store_key(std::path::Path::new("store.enc")).unwrap();
        assert!(key.ends_with("store.enc"));
        assert!(key.starts_with('/'));
    }

    #[test]
    fn missing_agent_is_treated_as_no_unlock() {
        let temp = tempdir().unwrap();
        let context = CommandContext {
            paths: StorePaths::with_store_file(temp.path().join("store.enc")).unwrap(),
            agent_paths: AgentPaths {
                runtime_dir: temp.path().join("runtime"),
                socket_path: temp.path().join("runtime/agent.sock"),
            },
        };

        let result = get_unlocked_env_for_run(&context, "work").unwrap();
        assert!(result.is_none());
    }
}
