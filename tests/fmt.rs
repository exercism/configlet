//! Tests of `configlet fmt`.

mod common;

use common::*;
use std::sync::MutexGuard;

fn formatted_dir() -> String {
    tests_dir()
        .join(".test_nim_track_repo")
        .display()
        .to_string()
}

fn unformatted_dir() -> String {
    tests_dir()
        .join(".test_elixir_track_repo")
        .display()
        .to_string()
}

/// Takes the lock, and sets up a formatted and an unformatted track.
fn setup() -> MutexGuard<'static, ()> {
    let guard = lock();
    setup_exercism_repo(
        "nim",
        &formatted_dir(),
        "ea91acb3edb6c7bc05dd3b050c0a566be6c3329e",
    );
    setup_exercism_repo(
        "elixir",
        &unformatted_dir(),
        "07448c4f870c15f8191196a2b01e8bf09708b8ce",
    );
    guard
}

fn header() -> String {
    let dir = unformatted_dir();
    format!(
        "Found 39 Concept Exercises and 118 Practice Exercises in {dir}/config.json\n\
         Looking for exercises that lack a formatted '.meta/config.json', '.approaches/config.json'\n\
         or '.articles/config.json' file...\n"
    )
}

const BOB_DIFF: &str = "\
--- exercises/practice/bob/.meta/config.json
+++ exercises/practice/bob/.meta/config.json
-  \"blurb\": \"Bob is a lackadaisical teenager. In conversation, his responses are very limited.\",
+  \"blurb\": \"Bob is a lackadaisical teenager. In conversation, his responses are very limited.\",
";

const BOB_PATH: &str = "exercises/practice/bob/.meta/config.json";

#[test]
fn unformatted_track() {
    let _guard = setup();
    let dir = unformatted_dir();
    let not_formatted =
        std::fs::read_to_string(tests_dir().join("expected/fmt_elixir_not_formatted.txt")).unwrap();
    let expected = format!(
        "{}The below paths are relative to '{dir}'\n{not_formatted}",
        header()
    );
    check(1, &format!("-t {dir} fmt"), &expected);
}

#[test]
fn unformatted_exercise() {
    let _guard = setup();
    let dir = unformatted_dir();
    let expected = format!(
        "{}The below paths are relative to '{dir}'\nNot formatted: {BOB_PATH}\n",
        header()
    );
    check(1, &format!("-t {dir} fmt -e bob"), &expected);
}

#[test]
fn exercise_that_does_not_exist() {
    let _guard = setup();
    let dir = unformatted_dir();
    let first_line = header().lines().next().unwrap().to_string();
    let expected = format!(
        "{first_line}\nThe `-e, --exercise` option was used to specify an exercise slug, but `foo` is not an slug in the track config:\n{dir}/config.json\n"
    );
    check(1, &format!("-t {dir} fmt -e foo"), &expected);
}

#[test]
fn update_without_yes() {
    let _guard = setup();
    let dir = unformatted_dir();
    assert_eq!(
        run_with_input(&format!("-t {dir} fmt --update -e bob"), "n").1,
        1
    );
    check_no_diff(&dir);
}

#[test]
fn update_unformatted_exercise() {
    let _guard = setup();
    let dir = unformatted_dir();
    assert_eq!(run(&format!("-t {dir} fmt --update --yes -e bob")).1, 0);
    check_diff_then_restore(&dir, BOB_DIFF, BOB_PATH);
}

#[test]
fn update_formatted_exercise() {
    let _guard = setup();
    let dir = formatted_dir();
    assert_eq!(run(&format!("-t {dir} fmt --update --yes -e bob")).1, 0);
    check_no_diff(&dir);
}

#[test]
fn update_track() {
    let _guard = setup();
    let dir = formatted_dir();
    assert_eq!(run(&format!("-t {dir} fmt --update --yes")).1, 0);
    let expected = r#"--- config.json
+++ config.json
-    "concept": [],
-        "topics": null,
-  "concepts": [],
-  "key_features": [],
+    "execution_mode/compiled",
-    "typing/static",
-    "typing/strong",
-    "execution_mode/compiled",
-    "platform/windows",
-    "platform/mac",
+    "platform/mac",
+    "platform/windows",
+    "typing/static",
+    "typing/strong",
"#;
    check_diff_then_restore(&dir, expected, "config.json");
}
