#[cfg(test)]
use std::ffi::OsString;
use std::{
    collections::BTreeMap,
    process::{Command, ExitCode, Stdio},
};

use rpassword::prompt_password;

use crate::{
    commands::agent::get_unlocked_env_for_run,
    commands::{CommandContext, CommandOutcome},
    errors::CliError,
    store::load_store,
};

pub fn execute(
    context: &CommandContext,
    env: String,
    program: String,
    args: Vec<String>,
) -> Result<CommandOutcome, CliError> {
    let exit_code = run_with_optional_password(context, &env, None, &program, &args)?;
    Ok(CommandOutcome::Exit(exit_code))
}

pub fn run_with_password(
    context: &CommandContext,
    env_name: &str,
    password: &str,
    program: &str,
    args: &[String],
) -> Result<ExitCode, CliError> {
    run_with_optional_password(context, env_name, Some(password), program, args)
}

fn run_with_optional_password(
    context: &CommandContext,
    env_name: &str,
    password: Option<&str>,
    program: &str,
    args: &[String],
) -> Result<ExitCode, CliError> {
    let overlay = if let Some(vars) = get_unlocked_env_for_run(context, env_name)? {
        vars
    } else {
        let password = match password {
            Some(password) => password.to_string(),
            None => prompt_password("Password: ").map_err(|error| CliError::CommandExecution {
                program: "password prompt".to_string(),
                message: error.to_string(),
            })?,
        };
        let store = load_store(&context.paths, &password)?;
        let selected_env = store
            .environments
            .get(env_name)
            .ok_or_else(|| CliError::EnvironmentNotFound(env_name.to_string()))?;
        selected_env.vars.clone()
    };

    run_program(program, args, &overlay)
}

fn run_program(
    program: &str,
    args: &[String],
    overlay: &BTreeMap<String, String>,
) -> Result<ExitCode, CliError> {
    let mut command = Command::new(program);
    command.args(args);
    command.stdin(Stdio::inherit());
    command.stdout(Stdio::inherit());
    command.stderr(Stdio::inherit());

    apply_env_overlay(&mut command, overlay);

    let status = command.status().map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => CliError::CommandNotFound(program.to_string()),
        _ => CliError::CommandExecution {
            program: program.to_string(),
            message: error.to_string(),
        },
    })?;

    Ok(exit_code_from_status(status))
}

fn apply_env_overlay(command: &mut Command, overlay: &BTreeMap<String, String>) {
    for (key, value) in overlay {
        command.env(key, value);
    }
}

fn exit_code_from_status(status: std::process::ExitStatus) -> ExitCode {
    match status.code() {
        Some(code) => ExitCode::from(code as u8),
        None => ExitCode::from(1),
    }
}

#[cfg(test)]
pub fn collect_overlay_env(
    current: impl IntoIterator<Item = (OsString, OsString)>,
    overlay: &BTreeMap<String, String>,
) -> BTreeMap<OsString, OsString> {
    let mut merged = current.into_iter().collect::<BTreeMap<_, _>>();
    for (key, value) in overlay {
        merged.insert(OsString::from(key), OsString::from(value));
    }
    merged
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, ffi::OsString, process::ExitCode};

    use tempfile::tempdir;

    use super::{collect_overlay_env, run_with_optional_password, run_with_password};
    use crate::{
        agent::{
            AgentPaths, AgentRequest, AgentState, StoreSnapshot, bind_listener, send_request,
            spawn_server,
        },
        commands::CommandContext,
        commands::agent::store_key,
        store::{Environment, Store, StorePaths, write_new_store},
    };

    #[test]
    fn overlay_replaces_existing_values() {
        let mut overlay = BTreeMap::new();
        overlay.insert("TOKEN".to_string(), "secret".to_string());
        overlay.insert("NEW_KEY".to_string(), "value".to_string());

        let merged = collect_overlay_env(
            [
                (OsString::from("TOKEN"), OsString::from("old")),
                (OsString::from("BASE"), OsString::from("present")),
            ],
            &overlay,
        );

        assert_eq!(
            merged.get(&OsString::from("TOKEN")),
            Some(&OsString::from("secret"))
        );
        assert_eq!(
            merged.get(&OsString::from("BASE")),
            Some(&OsString::from("present"))
        );
        assert_eq!(
            merged.get(&OsString::from("NEW_KEY")),
            Some(&OsString::from("value"))
        );
    }

    #[test]
    fn run_returns_child_exit_code() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        let mut store = Store::new();
        store.environments.insert(
            "work".to_string(),
            Environment {
                vars: BTreeMap::new(),
            },
        );
        write_new_store(&paths, &store, "pw").unwrap();

        let context = CommandContext {
            agent_paths: AgentPaths {
                runtime_dir: temp.path().join("runtime"),
                socket_path: temp.path().join("runtime/agent.sock"),
            },
            paths,
        };
        let args = vec!["-c".to_string(), "exit 7".to_string()];
        let exit_code = run_with_password(&context, "work", "pw", "/bin/sh", &args).unwrap();

        assert_eq!(exit_code, ExitCode::from(7));
    }

    #[test]
    fn run_fails_for_missing_environment() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        write_new_store(&paths, &Store::new(), "pw").unwrap();

        let context = CommandContext {
            agent_paths: AgentPaths {
                runtime_dir: temp.path().join("runtime"),
                socket_path: temp.path().join("runtime/agent.sock"),
            },
            paths,
        };
        let error = run_with_password(&context, "missing", "pw", "/bin/true", &[]).unwrap_err();

        assert_eq!(error.to_string(), "environment 'missing' does not exist");
    }

    #[test]
    fn run_uses_agent_unlock_without_password_prompt() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        let agent_paths = AgentPaths {
            runtime_dir: temp.path().join("runtime"),
            socket_path: temp.path().join("runtime/agent.sock"),
        };
        let mut store = Store::new();
        store.environments.insert(
            "work".to_string(),
            Environment {
                vars: BTreeMap::from([(
                    "OPENAI_API_KEY".to_string(),
                    "sk-agent-value".to_string(),
                )]),
            },
        );
        write_new_store(&paths, &store, "pw").unwrap();

        let listener = bind_listener(&agent_paths).unwrap();
        let handle = spawn_server(
            listener,
            std::sync::Arc::new(std::sync::Mutex::new(AgentState::default())),
        )
        .unwrap();

        let snapshot = StoreSnapshot::from_path(&paths.store_file).unwrap();
        let response = send_request(
            &agent_paths.socket_path,
            &AgentRequest::Unlock {
                store_key: store_key(&paths.store_file).unwrap(),
                env: "work".to_string(),
                vars: BTreeMap::from([(
                    "OPENAI_API_KEY".to_string(),
                    "sk-agent-value".to_string(),
                )]),
                ttl_seconds: 60,
                store_snapshot: snapshot,
            },
        )
        .unwrap();
        assert!(matches!(response, crate::agent::AgentResponse::Ok));

        let context = CommandContext { agent_paths, paths };
        let output_path = temp.path().join("child-output.txt");
        let args = vec![
            "-c".to_string(),
            format!(
                "printf '%s' \"$OPENAI_API_KEY\" > {}",
                output_path.display()
            ),
        ];
        let exit_code =
            run_with_optional_password(&context, "work", None, "/bin/sh", &args).unwrap();

        assert_eq!(exit_code, ExitCode::SUCCESS);
        assert_eq!(
            std::fs::read_to_string(output_path).unwrap(),
            "sk-agent-value"
        );
        handle.shutdown();
    }

    #[test]
    fn invalidated_unlock_falls_back_to_password_path() {
        let temp = tempdir().unwrap();
        let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
        let agent_paths = AgentPaths {
            runtime_dir: temp.path().join("runtime"),
            socket_path: temp.path().join("runtime/agent.sock"),
        };
        let mut store = Store::new();
        store.environments.insert(
            "work".to_string(),
            Environment {
                vars: BTreeMap::from([("OPENAI_API_KEY".to_string(), "sk-old-value".to_string())]),
            },
        );
        write_new_store(&paths, &store, "pw").unwrap();

        let listener = bind_listener(&agent_paths).unwrap();
        let handle = spawn_server(
            listener,
            std::sync::Arc::new(std::sync::Mutex::new(AgentState::default())),
        )
        .unwrap();

        let initial_snapshot = StoreSnapshot::from_path(&paths.store_file).unwrap();
        let unlock_response = send_request(
            &agent_paths.socket_path,
            &AgentRequest::Unlock {
                store_key: store_key(&paths.store_file).unwrap(),
                env: "work".to_string(),
                vars: BTreeMap::from([("OPENAI_API_KEY".to_string(), "sk-old-value".to_string())]),
                ttl_seconds: 60,
                store_snapshot: initial_snapshot,
            },
        )
        .unwrap();
        assert!(matches!(unlock_response, crate::agent::AgentResponse::Ok));

        let mut updated_store =
            Store::decrypt(&std::fs::read(&paths.store_file).unwrap(), "pw").unwrap();
        updated_store
            .environments
            .get_mut("work")
            .unwrap()
            .vars
            .insert("OPENAI_API_KEY".to_string(), "sk-new-value".to_string());
        write_new_store(&paths, &updated_store, "pw").unwrap();

        let context = CommandContext { agent_paths, paths };
        let output_path = temp.path().join("child-fallback-output.txt");
        let args = vec![
            "-c".to_string(),
            format!(
                "printf '%s' \"$OPENAI_API_KEY\" > {}",
                output_path.display()
            ),
        ];
        let exit_code = run_with_password(&context, "work", "pw", "/bin/sh", &args).unwrap();

        assert_eq!(exit_code, ExitCode::SUCCESS);
        assert_eq!(
            std::fs::read_to_string(output_path).unwrap(),
            "sk-new-value"
        );
        handle.shutdown();
    }
}
