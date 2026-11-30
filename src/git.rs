//! Running `git`.

use crate::error::{Error, Result};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

/// Runs `git` with `args`, and returns its stdout and stderr interleaved,
/// and whether it succeeded.
fn git(args: &[&str]) -> Result<(String, bool)> {
    let run = || -> std::io::Result<(String, bool)> {
        let (mut reader, writer) = std::io::pipe()?;
        let mut child = Command::new("git")
            .args(args)
            .stdin(Stdio::null())
            .stdout(writer.try_clone()?)
            .stderr(writer)
            .spawn()?;
        let mut output = String::new();
        reader.read_to_string(&mut output)?;
        let success = child.wait()?.success();
        if !output.is_empty() && !output.ends_with('\n') {
            output.push('\n');
        }
        Ok((output, success))
    };
    run().map_err(|e| Error::Usage(e.to_string()))
}

/// Runs `git` with `args` in `dir`, and returns its output. If it fails,
/// prints its output and `msg` (or the command), and returns an error.
pub fn run_in(dir: &Path, args: &[&str], msg: &str) -> Result<String> {
    let dir_str = dir.to_string_lossy();
    let all: Vec<&str> = ["-C", &dir_str].iter().chain(args).copied().collect();
    let (output, success) = git(&all)?;
    if success {
        return Ok(output);
    }
    eprintln!("{output}");
    if msg.is_empty() {
        eprintln!("Error when running `git {}`", args.join(" "));
    } else {
        eprintln!("{msg}");
    }
    Err(Error::Usage(String::new()))
}

/// Clones the Exercism repo named `repo_name` to `dest`.
pub fn clone_exercism_repo(repo_name: &str, dest: &Path) -> Result {
    let url = format!("https://github.com/exercism/{repo_name}");
    eprint!("Cloning {url}... ");
    let (output, success) = git(&[
        "clone",
        "--single-branch",
        "--",
        &url,
        &dest.to_string_lossy(),
    ])?;
    if !success {
        eprintln!("failure");
        eprintln!("{output}");
        return Err(Error::Failed);
    }
    eprintln!("success");
    Ok(())
}
