use crate::errors::CliError;

pub fn execute(_env: String, _program: String, _args: Vec<String>) -> Result<(), CliError> {
    Err(CliError::not_implemented("run"))
}
