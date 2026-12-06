//! The error that ends a command, and how it is shown.

use crate::cli::show_help_on_stderr;
use crate::log;

#[derive(Debug)]
pub enum Error {
    /// Shown as "Error: <message>", followed by the help.
    Usage(String),
    /// Shown as "Error: <message>".
    Fatal(String),
    /// Shown as it is.
    Message(String),
    /// Shown as nothing, because the command has already said what went wrong.
    Failed,
}

pub type Result<T = ()> = std::result::Result<T, Error>;

impl Error {
    /// Writes the error to stderr.
    pub fn report(&self) {
        let write = |msg: &str| eprintln!("{}{msg}", log::red_stderr("Error: "));
        match self {
            Error::Usage(msg) => {
                write(msg);
                show_help_on_stderr();
            }
            Error::Fatal(msg) => write(msg),
            Error::Message(msg) => eprintln!("{msg}"),
            Error::Failed => (),
        }
    }
}
