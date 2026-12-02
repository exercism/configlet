//! Tests of `configlet create`.

mod common;

use common::*;
use std::sync::MutexGuard;

fn track_dir() -> String {
    tests_dir()
        .join(".test_elixir_track_repo")
        .display()
        .to_string()
}

fn setup() -> MutexGuard<'static, ()> {
    let guard = lock();
    setup_prob_specs();
    let dir = track_dir();
    setup_exercism_repo("elixir", &dir, "10a13b6b3b5491511c6e50f3a907d014f263221f");
    git_ok(&["-C", &dir, "clean", "-fdq"]);
    guard
}

fn create(args: &str) -> String {
    format!("-t {} create {args}", track_dir())
}

/// Returns the `git diff` of the track, with each UUID replaced by `<UUID>`.
fn diff_without_uuids() -> String {
    git_diff_concise(&track_dir())
        .lines()
        .map(|l| match l.find("\"uuid\": \"") {
            Some(i) => format!("{}\"uuid\": \"<UUID>\",\n", &l[..i]),
            None => format!("{l}\n"),
        })
        .collect()
}

const UPDATING: &str = "Updating cached 'problem-specifications' data...\n";

fn practice_status(extra: &[&str]) -> String {
    let mut files = vec![
        "exercises/practice/foo/.docs/instructions.md",
        "exercises/practice/foo/.meta/config.json",
        "exercises/practice/foo/.meta/example.ex",
        "exercises/practice/foo/lib/foo.ex",
        "exercises/practice/foo/test/foo_test.exs",
    ];
    files.extend_from_slice(extra);
    files.sort();
    let added: String = files.iter().map(|f| format!("A  {f}\n")).collect();
    format!("M  config.json\n{added}")
}

#[test]
fn errors() {
    let _guard = setup();
    let config = format!("{}/config.json", track_dir());
    check(
        1,
        &create(""),
        "Please specify `--practice-exercise <slug>`, `--concept-exercise <slug>`, `--article <slug>` or `--approach <slug>`\n",
    );
    for kind in ["concept", "practice"] {
        check(
            1,
            &create(&format!("--{kind}-exercise=lasagna")),
            &format!(
                "There already is a concept exercise with `lasagna` as the slug in the track config:\n{config}\n"
            ),
        );
        check(
            1,
            &create(&format!("--{kind}-exercise=leap")),
            &format!(
                "There already is a practice exercise with `leap` as the slug in the track config:\n{config}\n"
            ),
        );
    }
    check(
        1,
        &create("--concept-exercise=hangman"),
        &format!(
            "{UPDATING}There already is an exercise with `hangman` as the slug in the problem specifications repo\n"
        ),
    );
    check(
        1,
        &create("--concept-exercise=bar --difficulty 4"),
        "The difficulty argument is not supported for concept exercises\n",
    );
}

#[test]
fn concept_exercise() {
    let _guard = setup();
    check(
        0,
        &create("--concept-exercise=foo-bar"),
        &format!("{UPDATING}Created concept exercise 'foo-bar'.\n"),
    );
    let expected_diff = r#"--- config.json
+++ config.json
+      },
+      {
+        "slug": "foo-bar",
+        "name": "Foo Bar",
+        "uuid": "<UUID>",
+        "concepts": [],
+        "prerequisites": []
"#;
    assert_eq!(diff_without_uuids(), expected_diff);
    let expected_status = "M  config.json
A  exercises/concept/foo-bar/.docs/instructions.md
A  exercises/concept/foo-bar/.docs/introduction.md
A  exercises/concept/foo-bar/.meta/config.json
A  exercises/concept/foo-bar/.meta/exemplar.ex
A  exercises/concept/foo-bar/lib/foo_bar.ex
A  exercises/concept/foo-bar/test/foo_bar_test.exs
";
    check_status_then_reset(&track_dir(), expected_status);
}

#[test]
fn concept_exercise_offline() {
    let _guard = setup();
    check(
        0,
        &create("--concept-exercise=foo --offline"),
        "Created concept exercise 'foo'.\n",
    );
    let expected_status = "M  config.json
A  exercises/concept/foo/.docs/instructions.md
A  exercises/concept/foo/.docs/introduction.md
A  exercises/concept/foo/.meta/config.json
A  exercises/concept/foo/.meta/exemplar.ex
A  exercises/concept/foo/lib/foo.ex
A  exercises/concept/foo/test/foo_test.exs
";
    check_status_then_reset(&track_dir(), expected_status);
}

#[test]
fn practice_exercise() {
    let _guard = setup();
    check(
        0,
        &create("--practice-exercise=foo"),
        &format!("{UPDATING}Created practice exercise 'foo'.\n"),
    );
    check_status_then_reset(&track_dir(), &practice_status(&[]));
    check(
        0,
        &create("--practice-exercise=foo --offline"),
        "Created practice exercise 'foo'.\n",
    );
    check_status_then_reset(&track_dir(), &practice_status(&[]));
}

#[test]
fn practice_exercise_with_difficulty() {
    let _guard = setup();
    check(
        0,
        &create("--practice-exercise=foo --difficulty=5"),
        &format!("{UPDATING}Created practice exercise 'foo'.\n"),
    );
    let expected_diff = r#"--- config.json
+++ config.json
+      },
+      {
+        "slug": "foo",
+        "name": "foo",
+        "uuid": "<UUID>",
+        "practices": [],
+        "prerequisites": [],
+        "difficulty": 5
"#;
    assert_eq!(diff_without_uuids(), expected_diff);
    check_status_then_reset(&track_dir(), &practice_status(&[]));
}

#[test]
fn practice_exercise_with_author() {
    let _guard = setup();
    check(
        0,
        &create("--practice-exercise=foo --author=bar"),
        &format!("{UPDATING}Created practice exercise 'foo'.\n"),
    );
    let expected_config = r#"{
  "authors": [
    "bar"
  ],
  "files": {
    "solution": [
      "lib/foo.ex"
    ],
    "test": [
      "test/foo_test.exs"
    ],
    "example": [
      ".meta/example.ex"
    ]
  },
  "blurb": ""
}
"#;
    let config = std::fs::read_to_string(format!(
        "{}/exercises/practice/foo/.meta/config.json",
        track_dir()
    ))
    .unwrap();
    assert_eq!(config, expected_config);
    check_status_then_reset(&track_dir(), &practice_status(&[]));
}

#[test]
fn practice_exercise_with_editor_and_invalidator_files() {
    let _guard = setup();
    let path = format!("{}/config.json", track_dir());
    let config = std::fs::read_to_string(&path).unwrap();
    let files = r#""files": {"#;
    let with_more_files =
        config.replacen(files, &format!(r#"{files} "editor": ["lib/%{{snake_slug}}_editor.ex"], "invalidator": ["lib/%{{snake_slug}}_invalidator.ex"],"#), 1);
    std::fs::write(&path, with_more_files).unwrap();
    check(
        0,
        &create("--practice-exercise=foo"),
        &format!("{UPDATING}Created practice exercise 'foo'.\n"),
    );
    let expected_config = r#"{
  "authors": [],
  "files": {
    "solution": [
      "lib/foo.ex"
    ],
    "test": [
      "test/foo_test.exs"
    ],
    "example": [
      ".meta/example.ex"
    ],
    "editor": [
      "lib/foo_editor.ex"
    ],
    "invalidator": [
      "lib/foo_invalidator.ex"
    ]
  },
  "blurb": ""
}
"#;
    let config = std::fs::read_to_string(format!(
        "{}/exercises/practice/foo/.meta/config.json",
        track_dir()
    ))
    .unwrap();
    assert_eq!(config, expected_config);
    let status = practice_status(&[
        "exercises/practice/foo/lib/foo_editor.ex",
        "exercises/practice/foo/lib/foo_invalidator.ex",
    ]);
    check_status_then_reset(&track_dir(), &status);
}
