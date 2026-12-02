//! configlet: the official tool for managing Exercism language track repositories.

mod cli;
mod config;
mod create;
mod error;
mod fmt;
mod fs;
mod generate;
mod git;
mod info;
mod lint;
mod log;
mod probspecs;
mod prompt;
mod sync;
#[cfg(test)]
mod test_support;
mod uuid;

use cli::{Action, Shell};
use std::process::ExitCode;

/// Exits with 0 on SIGTERM, and restores the default behavior of SIGPIPE, so
/// that writing to a closed pipe ends the program quietly.
#[cfg(unix)]
fn handle_signals() {
    unsafe extern "C" {
        fn signal(signum: i32, handler: usize) -> usize;
    }
    extern "C" fn exit_successfully(_: i32) {
        std::process::exit(0);
    }
    const SIGPIPE: i32 = 13;
    const SIGTERM: i32 = 15;
    const SIG_DFL: usize = 0;
    // SAFETY: Both handlers are valid for the whole run of the program.
    unsafe {
        signal(SIGPIPE, SIG_DFL);
        signal(SIGTERM, exit_successfully as *const () as usize);
    }
}

#[cfg(not(unix))]
fn handle_signals() {}

fn main() -> ExitCode {
    handle_signals();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            e.report();
            ExitCode::FAILURE
        }
    }
}

fn run() -> error::Result {
    let params: Vec<String> = std::env::args().skip(1).collect();
    let conf = cli::parse(&params)?;
    log::set_verbosity(conf.verbosity);
    let track_dir = &fs::normalize(&conf.track_dir);
    match conf.action {
        Action::Help => cli::show_help(),
        Action::Version => println!("{}", cli::VERSION),
        Action::Completion(shell) => print!(
            "{}",
            match shell {
                // The parser makes sure that there is a shell.
                None | Some(Shell::Bash) => include_str!("../completions/configlet.bash"),
                Some(Shell::Fish) => include_str!("../completions/configlet.fish"),
                Some(Shell::Zsh) => include_str!("../completions/configlet.zsh"),
            }
        ),
        Action::Config { .. } => println!("{}", probspecs::ProbSpecsDir::cache_dir().display()),
        Action::Create(opts) => create::create(track_dir, &opts)?,
        Action::Fmt(opts) => fmt::fmt(track_dir, &conf.track_dir, &opts)?,
        Action::Generate(opts) => generate::generate(track_dir, &opts)?,
        Action::Info { offline } => {
            let is_current_dir = conf.track_dir == cli::current_dir();
            info::info(track_dir, is_current_dir, offline)?
        }
        Action::Lint => lint::lint(track_dir)?,
        Action::Sync(opts) => sync::sync(track_dir, &opts)?,
        Action::Uuid(n) => uuid::uuid(n)?,
    }
    Ok(())
}
