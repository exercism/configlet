//! Running `git`.

use std::io::Read;
use std::process::{Command, Stdio};

/// Runs `git` with `args`, and returns its stdout and stderr interleaved, and
/// its exit code.
pub fn git(args: &[&str]) -> (String, i32) {
    let run = || -> std::io::Result<(String, i32)> {
        let (mut reader, writer) = std::io::pipe()?;
        let mut child = Command::new("git")
            .args(args)
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer)
            .spawn()?;
        let mut output = String::new();
        reader.read_to_string(&mut output)?;
        let code = child.wait()?.code().unwrap_or(-1);
        if !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        Ok((output, code))
    };
    run().unwrap_or_else(|e| crate::cli::show_error(&e.to_string()))
}

/// Runs `git` with `args`, and returns its output if it exits with 0.
/// Otherwise, prints its output and `msg` (or the command) to stderr, and
/// returns an error.
pub fn git_check(args: &[&str], msg: &str) -> Result<String, ()> {
    let (output, code) = git(args);
    if code == 0 {
        return Ok(output);
    }
    eprintln!("{output}");
    if msg.is_empty() {
        eprintln!("Error when running `git {}`", args.join(" "));
    } else {
        eprintln!("{msg}");
    }
    Err(())
}

/// Clones the Exercism repo named `repo_name` to `dest`. Exits if the clone fails.
pub fn clone_exercism_repo(repo_name: &str, dest: &str) {
    let url = format!("https://github.com/exercism/{repo_name}");
    eprint!("Cloning {url}... ");
    let (output, code) = git(&["clone", "--single-branch", "--", &url, dest]);
    if code == 0 {
        eprintln!("success");
    } else {
        eprintln!("failure");
        eprintln!("{output}");
        std::process::exit(1);
    }
}
