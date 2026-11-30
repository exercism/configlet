//! Tests of `configlet lint` and `configlet info`. The expected outputs come
//! from the Nim implementation of configlet.

mod common;

use common::*;

fn expected(name: &str, track: &str) -> String {
    std::fs::read_to_string(tests_dir().join("expected").join(name))
        .unwrap()
        .replace("{track}", track)
}

fn nim_track() -> String {
    let dir = tests_dir()
        .join(".test_nim_track_repo")
        .display()
        .to_string();
    setup_exercism_repo("nim", &dir, "736245965db724cafc5ec8e9dcae83c850b7c5a8");
    dir
}

#[test]
fn lint_track() {
    let _guard = lock();
    let dir = nim_track();
    check(
        1,
        &format!("-t {dir} lint"),
        &expected("lint_nim.txt", &dir),
    );
}

#[test]
fn lint_invalid_track() {
    let dir = tests_dir()
        .join("fixtures/invalid-track")
        .display()
        .to_string();
    check(
        1,
        &format!("-t {dir} lint"),
        &expected("lint_invalid_track.txt", &dir),
    );
}

#[test]
fn info() {
    let _guard = lock();
    setup_prob_specs();
    let dir = nim_track();
    check(
        0,
        &format!("-t {dir} info -o"),
        &expected("info_nim.txt", &dir),
    );
}

#[test]
fn info_without_config() {
    check_contains(
        1,
        "-t /nonexistent info",
        "Error: file does not exist: /nonexistent/config.json\n",
    );
}

#[test]
fn offline_without_cache() {
    let _guard = lock();
    let cache = std::env::temp_dir().join("configlet_rust_test_empty_cache");
    let (output, code) = run_in_cache(&format!("-t {} info -o", nim_track()), &cache);
    assert_eq!(code, 1);
    assert!(output.starts_with(
        "Error: --offline was passed, but there is no cached 'problem-specifications' repo at:\n"
    ));
}

/// Runs configlet with the cache directory `dir`.
fn run_in_cache(args: &str, dir: &std::path::Path) -> (String, i32) {
    let output = std::process::Command::new(BINARY)
        .args(args.split_whitespace())
        .env("XDG_CACHE_HOME", dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    (text, output.status.code().unwrap_or(-1))
}

#[test]
fn clones_and_then_updates_the_cache() {
    let _guard = lock();
    let cache = std::env::temp_dir().join("configlet_rust_test_new_cache");
    let _ = std::fs::remove_dir_all(&cache);
    let dir = nim_track();
    let (output, code) = run_in_cache(&format!("-t {dir} info"), &cache);
    assert!(
        output
            .starts_with("Cloning https://github.com/exercism/problem-specifications... success\n"),
        "{output}"
    );
    assert_eq!(code, 0);
    let (output, code) = run_in_cache(&format!("-t {dir} info"), &cache);
    assert!(
        output.starts_with("Updating cached 'problem-specifications' data...\n"),
        "{output}"
    );
    assert_eq!(code, 0);
    let _ = std::fs::remove_dir_all(&cache);
}
