//! Asking the user questions on the terminal.

use crate::cli::show_error;

/// Reads a line from stdin, without the line ending. Exits if stdin is closed.
pub fn read_line() -> String {
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(n) if n > 0 => line.trim_end_matches(['\n', '\r']).to_string(),
        _ => show_error("EOF reached"),
    }
}

/// Asks the user a yes/no question, and returns true if they answer yes.
pub fn confirm(question: &str) -> bool {
    loop {
        eprint!("{question} ([y]es/[n]o)? ");
        match read_line().to_lowercase().as_str() {
            "y" | "yes" => return true,
            "n" | "no" => return false,
            _ => eprintln!("Unrecognized response. Please answer [y]es or [n]o."),
        }
    }
}
