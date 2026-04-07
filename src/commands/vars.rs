use crate::errors::CliError;

pub fn list(_env: String) -> Result<(), CliError> {
    Err(CliError::not_implemented("list"))
}

pub fn show(_env: String, _reveal: bool) -> Result<(), CliError> {
    Err(CliError::not_implemented("show"))
}

pub fn set(_env: String, _key: String, _value: Option<String>) -> Result<(), CliError> {
    Err(CliError::not_implemented("set"))
}

pub fn unset(_env: String, _key: String) -> Result<(), CliError> {
    Err(CliError::not_implemented("unset"))
}
