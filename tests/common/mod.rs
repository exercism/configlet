//! Helpers for the tests that run the configlet binary.

#![allow(dead_code)]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};

pub const BINARY: &str = env!("CARGO_BIN_EXE_configlet");

pub fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// The cache directory that the tests give configlet, so that they don't
/// change the user's cached problem-specifications repo.
pub fn cache_dir() -> String {
    tests_dir().join(".cache").display().to_string()
}

pub fn prob_specs_dir() -> String {
    Path::new(&cache_dir())
        .join("exercism")
        .join("configlet")
        .join("problem-specifications")
        .display()
        .to_string()
}

/// Returns a command that runs configlet with the cache directory `cache_dir`.
/// configlet colors its output when `CI` is set, so the command removes it.
pub fn configlet(cache_dir: impl AsRef<Path>) -> Command {
    let mut command = Command::new(BINARY);
    command
        .env("XDG_CACHE_HOME", cache_dir.as_ref())
        .env("LOCALAPPDATA", cache_dir.as_ref())
        .env_remove("CI");
    command
}

/// Tests that share a track repo or the problem-specifications repo take
/// this lock, so that they run one at a time.
pub fn lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Runs configlet with the space-separated `args`, writing `input` to its
/// stdin. Returns its stdout and stderr (interleaved) and its exit code.
pub fn run_with_input(args: &str, input: &str) -> (String, i32) {
    let (mut reader, writer) = std::io::pipe().unwrap();
    let mut child = configlet(cache_dir())
        .args(args.split_whitespace())
        .stdin(Stdio::piped())
        .stdout(writer.try_clone().unwrap())
        .stderr(writer)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let _ = stdin.write_all(input.as_bytes());
    drop(stdin);
    let mut output = String::new();
    reader.read_to_string(&mut output).unwrap();
    let code = child.wait().unwrap().code().unwrap_or(-1);
    (output, code)
}

pub fn run(args: &str) -> (String, i32) {
    run_with_input(args, "")
}

/// On Windows, configlet prints paths with `\` separators, and the expected
/// output builds them with `/`. On Windows, this returns `s` with every `\`
/// replaced by `/`, so that the tests can compare the two.
pub fn with_slashes(s: &str) -> String {
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s.to_string()
    }
}

/// Runs configlet, and checks its exit code and output.
#[track_caller]
pub fn check(expected_code: i32, args: &str, expected_output: &str) {
    let (output, code) = run(args);
    assert_eq!(
        with_slashes(&output),
        with_slashes(expected_output),
        "output of `configlet {args}`"
    );
    assert_eq!(code, expected_code, "exit code of `configlet {args}`");
}

/// Runs configlet, and checks its exit code and that its output contains `expected`.
#[track_caller]
pub fn check_contains(expected_code: i32, args: &str, expected: &str) {
    let (output, code) = run(args);
    assert!(
        with_slashes(&output).contains(&with_slashes(expected)),
        "output of `configlet {args}`:\n{output}\nshould contain:\n{expected}"
    );
    assert_eq!(code, expected_code, "exit code of `configlet {args}`");
}

/// Removes the common leading whitespace from every non-blank line of `s`,
/// and removes the leading newline.
pub fn dedent(s: &str) -> String {
    let s = s.strip_prefix('\n').unwrap_or(s);
    let indent = s
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut result: String = s
        .lines()
        .map(|l| if l.len() >= indent { &l[indent..] } else { "" })
        .collect::<Vec<_>>()
        .join("\n");
    if s.ends_with('\n') {
        result.push('\n');
    }
    result
}

/// Runs `git` with `args`. Returns its stdout, and whether it succeeded.
pub fn git(args: &[&str]) -> (String, bool) {
    let output = Command::new("git")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        output.status.success(),
    )
}

#[track_caller]
pub fn git_ok(args: &[&str]) -> String {
    let (output, ok) = git(args);
    assert!(ok, "`git {}` failed", args.join(" "));
    output
}

/// Clones the Exercism repo `name` to `dest` (if it isn't there), and checks
/// out `hash`.
pub fn setup_exercism_repo(name: &str, dest: &str, hash: &str) {
    if !Path::new(dest).is_dir() {
        let url = format!("https://github.com/exercism/{name}");
        git_ok(&["clone", "--quiet", "--", &url, dest]);
    }
    git_ok(&["-C", dest, "checkout", "--quiet", "--force", hash]);
    // Some tests use commits where `average_run_time` is a float, which is
    // now an integer.
    let old = match name {
        "nim" => "3.0",
        "elixir" => "4.1",
        _ => return,
    };
    let path = format!("{dest}/config.json");
    let contents = std::fs::read_to_string(&path).unwrap();
    let new = old.split('.').next().unwrap();
    std::fs::write(
        &path,
        contents.replace(
            &format!("\"average_run_time\": {old}"),
            &format!("\"average_run_time\": {new}"),
        ),
    )
    .unwrap();
    git_ok(&[
        "-c",
        "user.name=configlet tests",
        "-c",
        "user.email=tests@example.com",
        "-C",
        dest,
        "commit",
        "--quiet",
        "--allow-empty",
        "-a",
        "-m",
        "config: convert `average_run_time` to int",
    ]);
}

/// Returns the lines of `git diff` in `dir` that begin with `+` or `-`.
pub fn git_diff_concise(dir: &str) -> String {
    let diff = git_ok(&[
        "--no-pager",
        "-C",
        dir,
        "diff",
        "--no-ext-diff",
        "--text",
        "--unified=0",
        "--no-prefix",
        "--color=never",
    ]);
    diff.lines()
        .filter(|l| l.starts_with(['+', '-']))
        .map(|l| format!("{l}\n"))
        .collect()
}

pub fn git_restore(dir: &str, arg: &str) {
    git_ok(&["-C", dir, "restore", arg]);
}

/// Checks the `git diff` in `dir`, and then restores the files matching `arg`.
#[track_caller]
pub fn check_diff_then_restore(dir: &str, expected_diff: &str, arg: &str) {
    let diff = git_diff_concise(dir);
    git_restore(dir, arg);
    assert_eq!(diff, expected_diff);
}

/// Checks the `git status` in `dir` after staging every change, and then
/// resets the repo.
#[track_caller]
pub fn check_status_then_reset(dir: &str, expected_status: &str) {
    git_ok(&["-C", dir, "add", "."]);
    let status = git_ok(&["--no-pager", "-C", dir, "status", "--short"]);
    git_ok(&["-C", dir, "reset", "--quiet", "--hard"]);
    assert_eq!(status, expected_status);
}

#[track_caller]
pub fn check_no_diff(dir: &str) {
    assert!(
        git(&["-C", dir, "diff", "--exit-code"]).1,
        "expected no diff in {dir}"
    );
}

/// Sets up the problem-specifications repo at a known state.
pub fn setup_prob_specs() {
    let dir = prob_specs_dir();
    std::fs::create_dir_all(Path::new(&dir).parent().unwrap()).unwrap();
    setup_exercism_repo(
        "problem-specifications",
        &dir,
        "daf620d47ed905409564dec5fa9610664e294bde",
    );
}
