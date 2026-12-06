//! Asking the user questions on the terminal.

use crate::error::{Error, Result};

/// Reads a line from stdin, without the line ending, and in lowercase.
/// Returns an error if stdin is closed.
pub fn read_line() -> Result<String> {
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(n) if n > 0 => Ok(line.trim_end_matches(['\n', '\r']).to_lowercase()),
        _ => Err(Error::Usage("EOF reached".into())),
    }
}

/// Asks the user a yes/no question, and returns true if they answer yes.
pub fn confirm(question: &str) -> Result<bool> {
    loop {
        eprint!("{question} ([y]es/[n]o)? ");
        match read_line()?.as_str() {
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => eprintln!("Unrecognized response. Please answer [y]es or [n]o."),
        }
    }
}

/// Returns true if `--update` was given, and either `--yes` was given or
/// the user answers yes to `question`.
pub fn should_update(update: bool, yes: bool, question: &str) -> Result<bool> {
    Ok(update && (yes || confirm(question)?))
}
