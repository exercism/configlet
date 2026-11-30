//! Helpers for unit tests that use real Exercism repos.

use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, MutexGuard};

fn git(args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .status()
        .is_ok_and(|s| s.success());
    assert!(ok, "`git {}` failed", args.join(" "));
}

/// Clones the Exercism repo `name` to `tests/<dir>` (if it isn't there),
/// checks out `hash`, and returns the path. The returned guard stops other
/// tests from using the repos at the same time.
pub fn repo(name: &str, dir: &str, hash: &str) -> (String, MutexGuard<'static, ()>) {
    static LOCK: Mutex<()> = Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join(dir)
        .display()
        .to_string();
    if !Path::new(&dest).is_dir() {
        std::fs::create_dir_all(Path::new(&dest).parent().unwrap()).unwrap();
        git(&[
            "clone",
            "--quiet",
            "--",
            &format!("https://github.com/exercism/{name}"),
            &dest,
        ]);
    }
    git(&["-C", &dest, "checkout", "--quiet", "--force", hash]);
    (dest, guard)
}

pub fn elixir(hash: &str) -> (String, MutexGuard<'static, ()>) {
    repo("elixir", ".test_elixir_track_repo", hash)
}

pub fn prob_specs(hash: &str) -> (String, MutexGuard<'static, ()>) {
    repo(
        "problem-specifications",
        ".cache/exercism/configlet/problem-specifications",
        hash,
    )
}
