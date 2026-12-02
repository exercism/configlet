//! Tests of `configlet generate`.

mod common;

use common::*;

fn track_dir() -> String {
    tests_dir()
        .join(".test_elixir_track_repo")
        .display()
        .to_string()
}

const DOCS: &str = "exercises/concept/bird-count/.docs";

/// Writes an `introduction.md.tpl` file for the `bird-count` Concept
/// Exercise, containing `placeholder`. Removes the `introduction.md` file if
/// `remove_intro` is true.
fn prepare_introduction_files(placeholder: &str, remove_intro: bool) {
    let intro = format!("{}/{DOCS}/introduction.md", track_dir());
    std::fs::write(
        format!("{intro}.tpl"),
        format!("# Introduction\n\n{placeholder}\n"),
    )
    .unwrap();
    if remove_intro {
        std::fs::remove_file(&intro).unwrap();
    }
}

#[test]
fn generate() {
    let _guard = lock();
    let dir = track_dir();
    setup_exercism_repo("elixir", &dir, "91ccf91940f32aff3726c772695b2de167d8192a");
    git_ok(&["-C", &dir, "clean", "-fdq"]);
    let cmd = format!("-t {dir} generate --update --yes");

    // There are no `.md.tpl` files.
    check(0, &cmd, "Every introduction file is up-to-date!\n");
    check_no_diff(&dir);

    // A valid placeholder with an invalid slug.
    prepare_introduction_files("%{concept:not-a-real-concept-slug}", false);
    assert_eq!(run(&cmd).1, 1);
    check_no_diff(&dir);

    // Valid placeholders, which produce the same `introduction.md` file.
    let missing = format!("Missing: {DOCS}/introduction.md\nGenerated 1 file\n");
    prepare_introduction_files("%{concept:recursion}", true);
    check(0, &cmd, &missing);
    check_no_diff(&dir);
    prepare_introduction_files("%{ concept : recursion }", true);
    check(0, &cmd, &missing);
    check_no_diff(&dir);

    // A valid placeholder for a different concept.
    prepare_introduction_files("%{ concept : atoms }", false);
    check(
        0,
        &cmd,
        &format!("Outdated: {DOCS}/introduction.md\nGenerated 1 file\n"),
    );
    let expected_diff = "--- exercises/concept/bird-count/.docs/introduction.md
+++ exercises/concept/bird-count/.docs/introduction.md
-## Recursion
+## Atoms
-Recursive functions are functions that call themselves.
-
-A recursive function needs to have at least one _base case_ and at least one _recursive case_.
-
-A _base case_ returns a value without calling the function again. A _recursive case_ calls the function again, modifying the input so that it will at some point match the base case.
-
-Very often, each case is written in its own function clause.
+Elixir's `atom` type represents a fixed constant. An atom's value is simply its own name. This gives us a type-safe way to interact with data. Atoms can be defined as follows:
-# base case
-def count([]), do: 0
-
-# recursive case
-def count([_head | tail]), do: 1 + count(tail)
+# All atoms are preceded with a ':' then follow with alphanumeric snake-cased characters
+variable = :an_atom
+
+_Atoms_ are internally represented by an integer in a lookup table, which are set automatically. It is not possible to change this internal value.
";
    check_diff_then_restore(&dir, expected_diff, &format!("{DOCS}/introduction.md"));
    std::fs::remove_file(format!("{dir}/{DOCS}/introduction.md.tpl")).unwrap();
}
