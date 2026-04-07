use crate::errors::CliError;

pub fn list() -> Result<(), CliError> {
    Err(CliError::not_implemented("env list"))
}

pub fn create(_name: String) -> Result<(), CliError> {
    Err(CliError::not_implemented("env create"))
}

pub fn delete(_name: String) -> Result<(), CliError> {
    Err(CliError::not_implemented("env delete"))
}

pub fn rename(_old: String, _new: String) -> Result<(), CliError> {
    Err(CliError::not_implemented("env rename"))
}
