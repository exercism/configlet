//! Printing at different verbosity levels, and colored output.

use crate::cli::Verbosity;
use std::io::IsTerminal;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

static VERBOSITY: AtomicU8 = AtomicU8::new(Verbosity::Normal as u8);

pub fn set_verbosity(v: Verbosity) {
    VERBOSITY.store(v as u8, Ordering::Relaxed);
}

pub fn verbosity() -> Verbosity {
    match VERBOSITY.load(Ordering::Relaxed) {
        0 => Verbosity::Quiet,
        1 => Verbosity::Normal,
        _ => Verbosity::Detailed,
    }
}

/// Runs `f` with the given verbosity, and then restores the previous verbosity.
pub fn with_verbosity<T>(v: Verbosity, f: impl FnOnce() -> T) -> T {
    let previous = verbosity();
    set_verbosity(v);
    let result = f();
    set_verbosity(previous);
    result
}

/// Prints a line to stdout, unless the verbosity is quiet.
macro_rules! normal {
    ($($arg:tt)*) => {
        if $crate::log::verbosity() != $crate::cli::Verbosity::Quiet {
            println!($($arg)*);
        }
    };
}

/// Prints a line to stdout if the verbosity is detailed.
macro_rules! detailed {
    ($($arg:tt)*) => {
        if $crate::log::verbosity() == $crate::cli::Verbosity::Detailed {
            println!($($arg)*);
        }
    };
}

pub(crate) use {detailed, normal};

fn should_use_color(is_terminal: bool) -> bool {
    std::env::var_os("CI").is_some()
        || (is_terminal
            && std::env::var_os("NO_COLOR").is_none()
            && std::env::var("TERM").unwrap_or_default() != "dumb")
}

pub static COLOR_STDOUT: LazyLock<bool> =
    LazyLock::new(|| should_use_color(std::io::stdout().is_terminal()));
pub static COLOR_STDERR: LazyLock<bool> =
    LazyLock::new(|| should_use_color(std::io::stderr().is_terminal()));

pub const RED: &str = "\x1b[31m";
pub const YELLOW: &str = "\x1b[33m";
pub const BLUE: &str = "\x1b[34m";
const RESET: &str = "\x1b[0m";

/// Returns `s` in the given color, if `use_color` is true.
pub fn colored(s: &str, color: &str, use_color: bool) -> String {
    if use_color {
        format!("{color}{s}{RESET}")
    } else {
        s.to_string()
    }
}

pub fn red_stderr(s: &str) -> String {
    colored(s, RED, *COLOR_STDERR)
}
