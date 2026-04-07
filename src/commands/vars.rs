use crate::{
    commands::{CommandContext, CommandOutcome},
    errors::CliError,
    store::{load_store, mutate_store},
};

pub fn list(context: &CommandContext, env: String) -> Result<CommandOutcome, CliError> {
    let password = prompt_password_for_read()?;
    let store = load_store(&context.paths, &password)?;
    let selected = store
        .environments
        .get(&env)
        .ok_or_else(|| CliError::EnvironmentNotFound(env.clone()))?;

    for key in selected.vars.keys() {
        println!("{key}");
    }

    Ok(CommandOutcome::Success)
}

pub fn show(
    context: &CommandContext,
    env: String,
    reveal: bool,
) -> Result<CommandOutcome, CliError> {
    let password = prompt_password_for_read()?;
    let store = load_store(&context.paths, &password)?;
    let selected = store
        .environments
        .get(&env)
        .ok_or_else(|| CliError::EnvironmentNotFound(env.clone()))?;

    if reveal {
        eprintln!("warning: printing plaintext secrets");
    }

    for (key, value) in &selected.vars {
        if reveal {
            println!("{key}={value}");
        } else {
            println!("{key}={}", mask_value(value));
        }
    }

    Ok(CommandOutcome::Success)
}

pub fn set(
    context: &CommandContext,
    env: String,
    key: String,
    value: Option<String>,
) -> Result<CommandOutcome, CliError> {
    let secret = match value {
        Some(value) => value,
        None => rpassword::prompt_password("Value: ").map_err(prompt_error)?,
    };
    let password = prompt_password_for_read()?;

    mutate_store(&context.paths, &password, |store| {
        let selected = store
            .environments
            .get_mut(&env)
            .ok_or_else(|| CliError::EnvironmentNotFound(env.clone()))?;
        selected.vars.insert(key.clone(), secret.clone());
        Ok(())
    })?;

    Ok(CommandOutcome::Success)
}

pub fn unset(
    context: &CommandContext,
    env: String,
    key: String,
) -> Result<CommandOutcome, CliError> {
    let password = prompt_password_for_read()?;

    mutate_store(&context.paths, &password, |store| {
        let selected = store
            .environments
            .get_mut(&env)
            .ok_or_else(|| CliError::EnvironmentNotFound(env.clone()))?;
        if selected.vars.remove(&key).is_none() {
            return Err(CliError::KeyNotFound {
                env: env.clone(),
                key: key.clone(),
            });
        }
        Ok(())
    })?;

    Ok(CommandOutcome::Success)
}

pub fn prompt_password_for_read() -> Result<String, CliError> {
    rpassword::prompt_password("Password: ").map_err(prompt_error)
}

fn prompt_error(error: std::io::Error) -> CliError {
    CliError::CommandExecution {
        program: "password prompt".to_string(),
        message: error.to_string(),
    }
}

fn mask_value(value: &str) -> String {
    if value.is_empty() {
        return "****".to_string();
    }

    let prefix_len = value.find('-').map(|index| (index + 1).min(4)).unwrap_or(0);
    let suffix_len = value.chars().count().min(4);
    let prefix: String = value.chars().take(prefix_len).collect();
    let suffix: String = value
        .chars()
        .rev()
        .take(suffix_len)
        .collect::<String>()
        .chars()
        .rev()
        .collect();

    if value.chars().count() <= 4 {
        "****".to_string()
    } else {
        format!("{prefix}****{suffix}")
    }
}

#[cfg(test)]
mod tests {
    use super::mask_value;

    #[test]
    fn masks_values_without_revealing_them() {
        assert_eq!(mask_value(""), "****");
        assert_eq!(mask_value("abcd"), "****");
        assert_eq!(mask_value("secretvalue"), "****alue");
        assert_eq!(mask_value("sk-12345678abcd"), "sk-****abcd");
    }
}
