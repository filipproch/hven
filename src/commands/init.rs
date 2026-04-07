use std::{fs, path::Path};

use rpassword::prompt_password;

use crate::{
    commands::{CommandContext, CommandOutcome},
    errors::CliError,
    store::{Store, write_new_store},
};

pub fn execute(context: &CommandContext, force: bool) -> Result<CommandOutcome, CliError> {
    if context.paths.store_file.exists() && !force {
        return Err(CliError::StoreAlreadyInitialized);
    }

    let password = prompt_password("New password: ").map_err(prompt_error)?;
    let confirm = prompt_password("Confirm password: ").map_err(prompt_error)?;
    if password != confirm {
        return Err(CliError::PasswordMismatch);
    }

    context.paths.ensure_dirs()?;
    ensure_config_file(&context.paths.config_file)?;
    write_new_store(&context.paths, &Store::new(), &password)?;
    Ok(CommandOutcome::Success)
}

fn ensure_config_file(path: &Path) -> Result<(), CliError> {
    if path.exists() {
        return Ok(());
    }

    fs::write(path, b"")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn prompt_error(error: std::io::Error) -> CliError {
    CliError::CommandExecution {
        program: "password prompt".to_string(),
        message: error.to_string(),
    }
}
