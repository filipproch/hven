use crate::{
    commands::{CommandContext, CommandOutcome},
    errors::CliError,
    store::{Environment, Store, load_store, mutate_store},
};

pub fn list(context: &CommandContext) -> Result<CommandOutcome, CliError> {
    let password = crate::commands::vars::prompt_password_for_read()?;
    let store = load_store(&context.paths, &password)?;

    for name in store.environments.keys() {
        println!("{name}");
    }

    Ok(CommandOutcome::Success)
}

pub fn create(context: &CommandContext, name: String) -> Result<CommandOutcome, CliError> {
    let password = crate::commands::vars::prompt_password_for_read()?;
    mutate_store(&context.paths, &password, |store| {
        if store.environments.contains_key(&name) {
            return Err(CliError::EnvironmentAlreadyExists(name.clone()));
        }
        store
            .environments
            .insert(name.clone(), Environment::default());
        Ok(())
    })?;
    Ok(CommandOutcome::Success)
}

pub fn delete(
    context: &CommandContext,
    name: String,
    yes: bool,
) -> Result<CommandOutcome, CliError> {
    if !yes && !confirm_delete(&name)? {
        return Err(CliError::Cancelled);
    }

    let password = crate::commands::vars::prompt_password_for_read()?;
    mutate_store(&context.paths, &password, |store| {
        if store.environments.remove(&name).is_none() {
            return Err(CliError::EnvironmentNotFound(name.clone()));
        }
        Ok(())
    })?;
    Ok(CommandOutcome::Success)
}

pub fn rename(
    context: &CommandContext,
    old: String,
    new: String,
) -> Result<CommandOutcome, CliError> {
    let password = crate::commands::vars::prompt_password_for_read()?;
    mutate_store(&context.paths, &password, |store| {
        rename_env(store, &old, &new)
    })?;
    Ok(CommandOutcome::Success)
}

fn rename_env(store: &mut Store, old: &str, new: &str) -> Result<(), CliError> {
    if store.environments.contains_key(new) {
        return Err(CliError::EnvironmentRenameConflict {
            from: old.to_string(),
            to: new.to_string(),
        });
    }

    let env = store
        .environments
        .remove(old)
        .ok_or_else(|| CliError::EnvironmentNotFound(old.to_string()))?;
    store.environments.insert(new.to_string(), env);
    Ok(())
}

fn confirm_delete(name: &str) -> Result<bool, CliError> {
    use std::io::{self, Write};

    let mut stdout = io::stdout();
    write!(stdout, "Delete environment '{name}'? [y/N]: ")?;
    stdout.flush()?;

    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    let answer = line.trim().to_ascii_lowercase();
    Ok(matches!(answer.as_str(), "y" | "yes"))
}

#[cfg(test)]
mod tests {
    use crate::{errors::CliError, store::Store};

    use super::rename_env;

    #[test]
    fn rename_moves_environment() {
        let mut store = Store::new();
        store
            .environments
            .insert("old".to_string(), Default::default());

        rename_env(&mut store, "old", "new").unwrap();

        assert!(store.environments.contains_key("new"));
        assert!(!store.environments.contains_key("old"));
    }

    #[test]
    fn rename_fails_if_destination_exists() {
        let mut store = Store::new();
        store
            .environments
            .insert("old".to_string(), Default::default());
        store
            .environments
            .insert("new".to_string(), Default::default());

        let error = rename_env(&mut store, "old", "new").unwrap_err();
        assert!(matches!(error, CliError::EnvironmentRenameConflict { .. }));
    }
}
