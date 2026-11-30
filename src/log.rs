//! Logging at different verbosity levels, and colored output.

use crate::cli::Verbosity;
use std::io::IsTerminal;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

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

/// Prints `msg` to stdout, unless the verbosity is quiet.
pub fn normal(msg: impl AsRef<str>) {
    if verbosity() != Verbosity::Quiet {
        println!("{}", msg.as_ref());
    }
}

/// Prints `msg` to stdout if the verbosity is detailed.
pub fn detailed(msg: impl AsRef<str>) {
    if verbosity() == Verbosity::Detailed {
        println!("{}", msg.as_ref());
    }
}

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

/// Set to true when `warn` prints a warning.
pub static PRINTED_WARNING: AtomicBool = AtomicBool::new(false);

/// Prints a warning to stdout. If `extra` is not empty, it is printed on its
/// own line without color.
pub fn warn(msg: &str, extra: &str, double_final_newline: bool) {
    if *COLOR_STDOUT {
        println!("{}", colored(msg, YELLOW, true));
    } else {
        println!("Warning: {msg}");
    }
    if !extra.is_empty() {
        println!("{extra}");
    }
    if double_final_newline {
        println!();
    }
    PRINTED_WARNING.store(true, Ordering::Relaxed);
}
