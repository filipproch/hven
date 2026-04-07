use std::{collections::BTreeMap, fs};

use havenv::{
    agent::AgentPaths,
    commands::{CommandContext, run::run_with_password},
    errors::CliError,
    store::{Environment, Store, StorePaths, load_store, mutate_store, write_new_store},
};
use tempfile::tempdir;

fn test_context() -> (tempfile::TempDir, StorePaths, CommandContext) {
    let temp = tempdir().unwrap();
    let paths = StorePaths::with_store_file(temp.path().join("store.enc")).unwrap();
    let agent_paths = AgentPaths {
        runtime_dir: temp.path().join("runtime"),
        socket_path: temp.path().join("runtime/agent.sock"),
    };
    let context = CommandContext {
        paths: paths.clone(),
        agent_paths,
    };
    (temp, paths, context)
}

#[test]
fn encrypted_store_flow_supports_create_set_unset() {
    let (_temp, paths, _context) = test_context();
    write_new_store(&paths, &Store::new(), "pw").unwrap();

    mutate_store(&paths, "pw", |store| {
        store
            .environments
            .insert("work".to_string(), Environment::default());
        Ok(())
    })
    .unwrap();

    mutate_store(&paths, "pw", |store| {
        let env = store.environments.get_mut("work").unwrap();
        env.vars
            .insert("OPENAI_API_KEY".to_string(), "sk-secret".to_string());
        env.vars
            .insert("DATABASE_URL".to_string(), "postgres://local".to_string());
        Ok(())
    })
    .unwrap();

    let store = load_store(&paths, "pw").unwrap();
    let work = store.environments.get("work").unwrap();
    assert_eq!(
        work.vars.get("OPENAI_API_KEY"),
        Some(&"sk-secret".to_string())
    );
    assert_eq!(
        work.vars.get("DATABASE_URL"),
        Some(&"postgres://local".to_string())
    );

    mutate_store(&paths, "pw", |store| {
        let env = store.environments.get_mut("work").unwrap();
        env.vars.remove("DATABASE_URL");
        Ok(())
    })
    .unwrap();

    let store = load_store(&paths, "pw").unwrap();
    let work = store.environments.get("work").unwrap();
    assert!(work.vars.contains_key("OPENAI_API_KEY"));
    assert!(!work.vars.contains_key("DATABASE_URL"));
}

#[test]
fn run_executes_child_with_selected_secret_overlay() {
    let (_temp, paths, context) = test_context();
    let mut store = Store::new();
    let mut vars = BTreeMap::new();
    vars.insert("OPENAI_API_KEY".to_string(), "sk-test-value".to_string());
    store
        .environments
        .insert("work".to_string(), Environment { vars });
    write_new_store(&paths, &store, "pw").unwrap();

    let output_path = paths.data_dir.join("child-output.txt");
    let script = format!(
        "printf '%s' \"$OPENAI_API_KEY\" > {}",
        output_path.display()
    );
    let args = vec!["-c".to_string(), script];

    let exit_code = run_with_password(&context, "work", "pw", "/bin/sh", &args).unwrap();

    assert_eq!(exit_code, std::process::ExitCode::SUCCESS);
    assert_eq!(fs::read_to_string(output_path).unwrap(), "sk-test-value");
}

#[test]
fn wrong_password_fails_cleanly_in_disk_flow() {
    let (_temp, paths, _context) = test_context();
    write_new_store(&paths, &Store::new(), "correct-password").unwrap();

    let error = load_store(&paths, "wrong-password").unwrap_err();
    assert_eq!(error.to_string(), "invalid password or corrupted store");
}

#[test]
fn missing_store_returns_specific_error() {
    let (_temp, paths, _context) = test_context();

    let error = load_store(&paths, "pw").unwrap_err();
    assert!(matches!(error, CliError::StoreNotInitialized));
}

#[test]
fn missing_key_failure_is_specific() {
    let (_temp, paths, _context) = test_context();
    let mut store = Store::new();
    store
        .environments
        .insert("work".to_string(), Environment::default());
    write_new_store(&paths, &store, "pw").unwrap();

    let error = mutate_store(&paths, "pw", |store| {
        let env = store.environments.get_mut("work").unwrap();
        if env.vars.remove("OPENAI_API_KEY").is_none() {
            return Err(CliError::KeyNotFound {
                env: "work".to_string(),
                key: "OPENAI_API_KEY".to_string(),
            });
        }
        Ok(())
    })
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        "key 'OPENAI_API_KEY' does not exist in environment 'work'"
    );
}
