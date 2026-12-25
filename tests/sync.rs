//! Tests of `configlet sync`.

mod common;

use common::*;
use std::sync::MutexGuard;

fn track_dir() -> String {
    tests_dir()
        .join(".test_nim_track_repo")
        .display()
        .to_string()
}

/// Takes the lock, and sets up problem-specifications and the Nim track at known states.
fn setup() -> MutexGuard<'static, ()> {
    let guard = lock();
    setup_prob_specs();
    let dir = track_dir();
    setup_exercism_repo("nim", &dir, "736245965db724cafc5ec8e9dcae83c850b7c5a8");
    git_ok(&["-C", &dir, "clean", "-fdq"]);
    guard
}

fn sync_offline() -> String {
    format!("-t {} sync -o", track_dir())
}

fn sync_offline_update() -> String {
    format!("{} --update", sync_offline())
}

/// Joins `lines`, with a newline after each one.
fn lines(lines: &[&str]) -> String {
    lines.iter().map(|l| format!("{l}\n")).collect()
}

const HEADER: &str = "Checking exercises...";
const FOOTER_UNSYNCED_DOCS: &str = "[warn] some exercises have unsynced docs";
const FOOTER_UNSYNCED_METADATA: &str = "[warn] some exercises have unsynced metadata";
const FOOTER_UNSYNCED_TESTS: &str = "[warn] some exercises have unsynced tests";
const FOOTER_SYNCED_TESTS: &str = "Every exercise has up-to-date tests!";

const BODY_UNSYNCED_DOCS: &str = "\
[warn] docs: instructions unsynced: hamming
[warn] docs: instructions unsynced: yacht";

const BODY_UNSYNCED_METADATA: &str = "\
[warn] metadata: unsynced: acronym
[warn] metadata: unsynced: armstrong-numbers
[warn] metadata: unsynced: collatz-conjecture
[warn] metadata: unsynced: darts
[warn] metadata: unsynced: grade-school
[warn] metadata: unsynced: hello-world
[warn] metadata: unsynced: high-scores
[warn] metadata: unsynced: resistor-color
[warn] metadata: unsynced: reverse-string
[warn] metadata: unsynced: scale-generator
[warn] metadata: unsynced: twelve-days
[warn] metadata: unsynced: two-fer
[warn] metadata: unsynced: yacht";

/// Returns the output of checking the tests of every exercise, between the
/// header and the footer.
fn body_unsynced_tests() -> String {
    std::fs::read_to_string(tests_dir().join("expected/sync_tests_unsynced.txt"))
        .unwrap()
        .trim_end()
        .to_string()
}

#[test]
fn track_config_not_found() {
    let _guard = setup();
    check(
        1,
        "-t my_missing_directory sync -o",
        "Error: cannot open: my_missing_directory/config.json\n",
    );
}

#[test]
fn exercise_that_does_not_exist() {
    let _guard = setup();
    let expected = format!(
        "The `-e, --exercise` option was used to specify an exercise slug, but `foo` is not an slug in the track config:\n{}/config.json\n",
        track_dir()
    );
    check(1, &format!("{} -e foo --docs", sync_offline()), &expected);
}

#[test]
fn tests_option_without_value_before_another_option() {
    let _guard = setup();
    let expected = lines(&[HEADER, "The `bob` exercise has up-to-date tests!"]);
    check(0, &format!("{} --tests -e bob", sync_offline()), &expected);
}

#[test]
fn up_to_date_exercise() {
    let _guard = setup();
    for scope in ["docs", "filepaths", "metadata", "tests"] {
        let expected = lines(&[
            HEADER,
            &format!("The `bob` exercise has up-to-date {scope}!"),
        ]);
        check(
            0,
            &format!("{} -e bob --{scope}", sync_offline()),
            &expected,
        );
    }
    let expected = lines(&[
        HEADER,
        "The `bob` exercise has up-to-date metadata!",
        "The `bob` exercise has up-to-date tests!",
    ]);
    check(
        0,
        &format!("{} -e bob --metadata --tests", sync_offline()),
        &expected,
    );
    let expected = lines(&[
        HEADER,
        "The `bob` exercise has up-to-date docs, filepaths, metadata, and tests!",
    ]);
    check(0, &format!("{} -e bob", sync_offline()), &expected);
}

#[test]
fn up_to_date_scope_with_every_exercise() {
    let _guard = setup();
    let expected = lines(&[HEADER, "Every exercise has up-to-date filepaths!"]);
    check(0, &format!("{} --filepaths", sync_offline()), &expected);
}

#[test]
fn exercise_renamed_with_problem_specifications_slug() {
    let _guard = setup();
    // Rename the `hamming` exercise to `hamming-distance`.
    let dir = track_dir();
    let config_path = format!("{dir}/config.json");
    let original_config = std::fs::read_to_string(&config_path).unwrap();
    let original_line = r#""slug": "hamming","#;
    assert!(original_config.contains(original_line));
    let original_dir = format!("{dir}/exercises/practice/hamming");
    let renamed_dir = format!("{dir}/exercises/practice/hamming-distance");
    std::fs::rename(&original_dir, &renamed_dir).unwrap();
    let sync_renamed = format!(
        "{} -e hamming-distance --docs --metadata --tests",
        sync_offline()
    );

    std::fs::write(
        &config_path,
        original_config.replace(original_line, r#""slug": "hamming-distance","#),
    )
    .unwrap();
    let without_key = run(&sync_renamed);

    let line_with_key = r#""slug": "hamming-distance", "problem_specifications_slug": "hamming","#;
    std::fs::write(
        &config_path,
        original_config.replace(original_line, line_with_key),
    )
    .unwrap();
    let with_key = run(&sync_renamed);

    std::fs::rename(&renamed_dir, &original_dir).unwrap();
    git_restore(&dir, &config_path);

    // Without `problem_specifications_slug`, it is a track-specific exercise.
    let expected = lines(&[
        HEADER,
        "The `hamming-distance` exercise has up-to-date docs!",
        "The `hamming-distance` exercise has up-to-date metadata!",
        "The `hamming-distance` exercise has up-to-date tests!",
    ]);
    assert_eq!(without_key, (expected, 0));

    // With `problem_specifications_slug`, it syncs against the upstream exercise.
    let expected = lines(&[
        HEADER,
        "[warn] docs: instructions unsynced: hamming-distance",
        "[warn] hamming-distance: missing 6 test cases",
        "       - disallow first strand longer (b9228bb1-465f-4141-b40f-1f99812de5a8)",
        "       - disallow second strand longer (dab38838-26bb-4fff-acbe-3b0a9bfeba2d)",
        "       - disallow left empty strand (db92e77e-7c72-499d-8fe6-9354d2bfd504)",
        "       - disallow empty first strand (b764d47c-83ff-4de2-ab10-6cfe4b15c0f3)",
        "       - disallow right empty strand (920cd6e3-18f4-4143-b6b8-74270bb8f8a3)",
        "       - disallow empty second strand (9ab9262f-3521-4191-81f5-0ed184a5aa89)",
        FOOTER_UNSYNCED_DOCS,
        FOOTER_UNSYNCED_TESTS,
    ]);
    assert_eq!(with_key, (expected, 1));
}

#[test]
fn unsynced_scope_for_one_exercise() {
    let _guard = setup();
    let s = sync_offline();
    check(
        1,
        &format!("{s} -e yacht --docs"),
        &lines(&[
            HEADER,
            "[warn] docs: instructions unsynced: yacht",
            FOOTER_UNSYNCED_DOCS,
        ]),
    );
    check(
        1,
        &format!("{s} -e darts --metadata"),
        &lines(&[
            HEADER,
            "[warn] metadata: unsynced: darts",
            FOOTER_UNSYNCED_METADATA,
        ]),
    );
    let isogram = lines(&[
        HEADER,
        "[warn] isogram: missing 1 test case",
        "       - word with duplicated character and with two hyphens (0d0b8644-0a1e-4a31-a432-2b3ee270d847)",
        FOOTER_UNSYNCED_TESTS,
    ]);
    check(1, &format!("{s} -e isogram --tests"), &isogram);
    // When given multiple exercises, configlet acts on only the final one.
    check(
        1,
        &format!("{s} -e grade-school -e isogram --tests"),
        &isogram,
    );
    check(1, &format!("{s} -e isogram"), &isogram);
}

#[test]
fn multiple_unsynced_scopes_for_one_exercise() {
    let _guard = setup();
    let expected = lines(&[
        HEADER,
        "[warn] docs: instructions unsynced: yacht",
        "[warn] metadata: unsynced: yacht",
        FOOTER_UNSYNCED_DOCS,
        FOOTER_UNSYNCED_METADATA,
    ]);
    check(
        1,
        &format!("{} -e yacht --docs --metadata", sync_offline()),
        &expected,
    );
    check(1, &format!("{} -e yacht", sync_offline()), &expected);
}

#[test]
fn unsynced_scope_with_every_exercise() {
    let _guard = setup();
    let s = sync_offline();
    check(
        1,
        &format!("{s} --docs"),
        &lines(&[HEADER, BODY_UNSYNCED_DOCS, FOOTER_UNSYNCED_DOCS]),
    );
    check(
        1,
        &format!("{s} --metadata"),
        &lines(&[HEADER, BODY_UNSYNCED_METADATA, FOOTER_UNSYNCED_METADATA]),
    );
    check(
        1,
        &format!("{s} --tests"),
        &lines(&[HEADER, &body_unsynced_tests(), FOOTER_UNSYNCED_TESTS]),
    );
    let all = lines(&[
        HEADER,
        BODY_UNSYNCED_DOCS,
        BODY_UNSYNCED_METADATA,
        &body_unsynced_tests(),
        FOOTER_UNSYNCED_DOCS,
        FOOTER_UNSYNCED_METADATA,
        FOOTER_UNSYNCED_TESTS,
    ]);
    check(1, &format!("{s} --docs --metadata --tests"), &all);
    check(1, &s, &all);
}

#[test]
fn update_metadata_without_yes_for_up_to_date_exercise() {
    let _guard = setup();
    let (_, code) = run(&format!("{} --metadata -e bob", sync_offline_update()));
    assert_eq!(code, 1);
    check_no_diff(&track_dir());
    let expected = lines(&[HEADER, "The `bob` exercise has up-to-date metadata!"]);
    check(
        0,
        &format!("{} --metadata -e bob --yes", sync_offline_update()),
        &expected,
    );
    check_no_diff(&track_dir());
}

#[test]
fn update_metadata_adds_missing_metadata() {
    let _guard = setup();
    let dir = track_dir();
    let expected_diff = "\
--- exercises/practice/diffie-hellman/.meta/config.json
+++ exercises/practice/diffie-hellman/.meta/config.json
-  \"blurb\": \"Diffie-Hellman key exchange.\",
-  \"authors\": [
-    \"ee7\"
-  ],
-  \"contributors\": [],
+  \"authors\": [],
-    \"solution\": [
-      \"diffie_hellman.nim\"
-    ],
-    \"test\": [
-      \"test_diffie_hellman.nim\"
-    ],
-    \"example\": [
-      \".meta/example.nim\"
-    ]
+    \"solution\": [],
+    \"test\": [],
+    \"example\": []
+  \"blurb\": \"Diffie-Hellman key exchange.\",
";
    let config_path = "exercises/practice/diffie-hellman/.meta/config.json";
    let absolute = format!("{dir}/{config_path}");
    let meta_dir = format!("{dir}/exercises/practice/diffie-hellman/.meta");
    let cmd = format!(
        "{} --metadata --yes -e diffie-hellman",
        sync_offline_update()
    );

    std::fs::remove_dir_all(&meta_dir).unwrap();
    let expected = lines(&[
        HEADER,
        "[warn] metadata: missing .meta directory: diffie-hellman",
        "Updated the metadata for 1 Practice Exercise",
        "The `diffie-hellman` exercise has up-to-date metadata!",
    ]);
    check(0, &cmd, &expected);
    git_restore(&dir, &format!("{meta_dir}/example.nim"));
    git_restore(&dir, &format!("{meta_dir}/tests.toml"));
    check_diff_then_restore(&dir, expected_diff, config_path);

    std::fs::remove_file(&absolute).unwrap();
    let expected = lines(&[
        HEADER,
        "[warn] metadata: missing .meta/config.json file: diffie-hellman",
        "Updated the metadata for 1 Practice Exercise",
        "The `diffie-hellman` exercise has up-to-date metadata!",
    ]);
    check(0, &cmd, &expected);
    check_diff_then_restore(&dir, expected_diff, config_path);

    // The `blurb`, `source`, and `source_url` are added again.
    let expected = lines(&[
        HEADER,
        "[warn] metadata: unsynced: diffie-hellman",
        "Updated the metadata for 1 Practice Exercise",
        "The `diffie-hellman` exercise has up-to-date metadata!",
    ]);
    for contents in [
        "",
        "{}",
        r#"{"blurb": ""}"#,
        r#"{"blurb": "", "source": "", "source_url": ""}"#,
    ] {
        std::fs::write(&absolute, contents).unwrap();
        check(0, &cmd, &expected);
        check_diff_then_restore(&dir, expected_diff, config_path);
    }
}

#[test]
fn update_metadata_for_one_exercise() {
    let _guard = setup();
    let expected = lines(&[
        HEADER,
        "[warn] metadata: unsynced: darts",
        "Updated the metadata for 1 Practice Exercise",
        "The `darts` exercise has up-to-date metadata!",
    ]);
    check(
        0,
        &format!("{} --metadata --yes -e darts", sync_offline_update()),
        &expected,
    );
    let expected_diff = "\
--- exercises/practice/darts/.meta/config.json
+++ exercises/practice/darts/.meta/config.json
-  \"blurb\": \"Write a function that returns the earned points in a single toss of a Darts game\",
-  \"contributors\": [],
+  \"blurb\": \"Write a function that returns the earned points in a single toss of a Darts game.\",
";
    check_diff_then_restore(
        &track_dir(),
        expected_diff,
        "exercises/practice/darts/.meta/config.json",
    );
}

#[test]
fn update_metadata_for_every_exercise() {
    let _guard = setup();
    let expected = lines(&[
        HEADER,
        BODY_UNSYNCED_METADATA,
        "Updated the metadata for 13 Practice Exercises",
        "Every exercise has up-to-date metadata!",
    ]);
    check(
        0,
        &format!("{} --metadata --yes", sync_offline_update()),
        &expected,
    );
    let expected_diff = r#"--- exercises/practice/acronym/.meta/config.json
+++ exercises/practice/acronym/.meta/config.json
-  "blurb": "Convert a long phrase to its acronym",
+  "blurb": "Convert a long phrase to its acronym.",
--- exercises/practice/armstrong-numbers/.meta/config.json
+++ exercises/practice/armstrong-numbers/.meta/config.json
-  "blurb": "Determine if a number is an Armstrong number",
+  "blurb": "Determine if a number is an Armstrong number.",
--- exercises/practice/collatz-conjecture/.meta/config.json
+++ exercises/practice/collatz-conjecture/.meta/config.json
-  "blurb": "Calculate the number of steps to reach 1 using the Collatz conjecture",
+  "blurb": "Calculate the number of steps to reach 1 using the Collatz conjecture.",
--- exercises/practice/darts/.meta/config.json
+++ exercises/practice/darts/.meta/config.json
-  "blurb": "Write a function that returns the earned points in a single toss of a Darts game",
-  "contributors": [],
+  "blurb": "Write a function that returns the earned points in a single toss of a Darts game.",
--- exercises/practice/grade-school/.meta/config.json
+++ exercises/practice/grade-school/.meta/config.json
-  "blurb": "Given students' names along with the grade that they are in, create a roster for the school",
+  "blurb": "Given students' names along with the grade that they are in, create a roster for the school.",
--- exercises/practice/hello-world/.meta/config.json
+++ exercises/practice/hello-world/.meta/config.json
-  "blurb": "The classical introductory exercise. Just say \"Hello, World!\"",
+  "blurb": "The classical introductory exercise. Just say \"Hello, World!\".",
--- exercises/practice/high-scores/.meta/config.json
+++ exercises/practice/high-scores/.meta/config.json
-  "blurb": "Manage a player's High Score list",
-  "contributors": [],
+  "blurb": "Manage a player's High Score list.",
--- exercises/practice/resistor-color/.meta/config.json
+++ exercises/practice/resistor-color/.meta/config.json
-  "blurb": "Convert a resistor band's color to its numeric representation",
-  "contributors": [],
+  "blurb": "Convert a resistor band's color to its numeric representation.",
--- exercises/practice/reverse-string/.meta/config.json
+++ exercises/practice/reverse-string/.meta/config.json
-  "blurb": "Reverse a string",
+  "blurb": "Reverse a string.",
--- exercises/practice/scale-generator/.meta/config.json
+++ exercises/practice/scale-generator/.meta/config.json
-  "blurb": "Generate musical scales, given a starting note and a set of intervals. ",
-  "contributors": [],
-  }
+  },
+  "blurb": "Generate musical scales, given a starting note and a set of intervals."
--- exercises/practice/twelve-days/.meta/config.json
+++ exercises/practice/twelve-days/.meta/config.json
-  "blurb": "Output the lyrics to 'The Twelve Days of Christmas'",
-  "contributors": [],
+  "blurb": "Output the lyrics to 'The Twelve Days of Christmas'.",
--- exercises/practice/two-fer/.meta/config.json
+++ exercises/practice/two-fer/.meta/config.json
-  "blurb": "Create a sentence of the form \"One for X, one for me.\"",
+  "blurb": "Create a sentence of the form \"One for X, one for me.\".",
--- exercises/practice/yacht/.meta/config.json
+++ exercises/practice/yacht/.meta/config.json
-  "blurb": "Score a single throw of dice in the game Yacht",
-  "contributors": [],
+  "blurb": "Score a single throw of dice in the game Yacht.",
"#;
    check_diff_then_restore(
        &track_dir(),
        expected_diff,
        "exercises/practice/*/.meta/config.json",
    );
}

const ERROR_UPDATE_CHOOSE: &str = "\
'-y, --yes' was provided to non-interactively update, but tests are in
the syncing scope and the tests updating mode is 'choose'.

You can either:
- use '--tests include' or '--tests exclude' to non-interactively include/exclude
  missing tests
- or narrow the syncing scope via some combination of '--docs', '--filepaths', and
  '--metadata' (removing '--tests' if it was passed)
- or remove '-y, --yes', and update by answering prompts

If no syncing scope option is provided, configlet uses the full syncing scope.
If '--tests' is provided without an argument, configlet uses the 'choose' mode.
";

const ERROR_NON_INTERACTIVE: &str = "\
configlet ran in a non-interactive context, but interaction was required because
'--update' was passed without '--yes', and at least one of docs, filepaths, and
metadata were in the syncing scope.

You can either:
- keep using configlet non-interactively, and add the '--yes' option to perform
  changes without confirmation
- or keep using configlet non-interactively, and remove the '--update' option so
  that configlet performs no changes
- or run the same command in an interactive terminal, to update by answering
  prompts
";

#[test]
fn update_tests_invalid_option_combinations() {
    let _guard = setup();
    for options in [
        "-y",
        "-y --docs",
        "-y --filepaths",
        "-y --metadata",
        "choose -y",
        "choose -y --docs",
        "choose -y --filepaths",
        "choose -y --metadata",
    ] {
        check_contains(
            1,
            &format!("{} --tests {options}", sync_offline_update()),
            ERROR_UPDATE_CHOOSE,
        );
        check_no_diff(&track_dir());
    }
    for options in [
        "",
        "--docs",
        "--filepaths",
        "--metadata",
        "--tests --docs",
        "--tests --filepaths",
        "--tests --metadata",
        "--docs --filepaths",
        "--docs --metadata",
        "--docs --filepaths --metadata",
        "--docs --filepaths --metadata --tests",
    ] {
        check_contains(
            1,
            &format!("{} {options}", sync_offline_update()),
            ERROR_NON_INTERACTIVE,
        );
        check_no_diff(&track_dir());
    }
}

const TESTS_TOML_HEADER_DIFF: &str = "\
-# This is an auto-generated file. Regular comments will be removed when this
-# file is regenerated. Regenerating will not touch any manually added keys,
-# so comments can be added in a \"comment\" key.
+# This is an auto-generated file.
+#
+# Regenerating this file via `configlet sync` will:
+# - Recreate every `description` key/value pair
+# - Recreate every `reimplements` key/value pair, where they exist in problem-specifications
+# - Remove any `include = true` key/value pair (an omitted `include` key implies inclusion)
+# - Preserve any other key/value pair
+#
+# As user-added comments (using the # character) will be removed when this file
+# is regenerated, comments can be added via a `comment` key.
";

fn anagram_diff_start() -> String {
    format!(
        "--- exercises/practice/anagram/.meta/tests.toml\n+++ exercises/practice/anagram/.meta/tests.toml\n{TESTS_TOML_HEADER_DIFF}"
    )
}

#[test]
fn update_tests_for_one_exercise() {
    let _guard = setup();
    let dir = track_dir();
    let update_tests = format!("{} --tests", sync_offline_update());
    let path = "exercises/practice/anagram/.meta/tests.toml";
    let included = lines(&[
        HEADER,
        "[info] anagram: included 1 missing test case",
        "The `anagram` exercise has up-to-date tests!",
    ]);
    let excluded = lines(&[
        HEADER,
        "[info] anagram: excluded 1 missing test case",
        "The `anagram` exercise has up-to-date tests!",
    ]);
    let diff_include = format!(
        "{}+include = false\n+\n+[03eb9bbe-8906-4ea0-84fa-ffe711b52c8b]\n+description = \"detects two anagrams\"\n\
         +reimplements = \"b3cca662-f50a-489e-ae10-ab8290a09bdc\"\n",
        anagram_diff_start()
    );
    let diff_exclude = format!(
        "{}+[03eb9bbe-8906-4ea0-84fa-ffe711b52c8b]\n+description = \"detects two anagrams\"\n+include = false\n\
         +reimplements = \"b3cca662-f50a-489e-ae10-ab8290a09bdc\"\n+\n",
        anagram_diff_start()
    );

    check(0, &format!("{update_tests} include -e anagram"), &included);
    check_diff_then_restore(&dir, &diff_include, path);
    check(0, &format!("{update_tests} exclude -e anagram"), &excluded);
    check_diff_then_restore(&dir, &diff_exclude, path);
    check(
        0,
        &format!("{update_tests} include -e anagram -y"),
        &included,
    );
    check_diff_then_restore(&dir, &diff_include, path);
    check(
        0,
        &format!("{update_tests} exclude -e anagram -y"),
        &excluded,
    );
    check_diff_then_restore(&dir, &diff_exclude, path);

    // The `choose` mode includes for 'y', excludes for 'n', and skips for 's'.
    assert_eq!(
        run_with_input(&format!("{update_tests} choose -e anagram"), "y").1,
        0
    );
    check_diff_then_restore(&dir, &diff_include, path);
    assert_eq!(
        run_with_input(&format!("{update_tests} choose -e anagram"), "n").1,
        0
    );
    check_diff_then_restore(&dir, &diff_exclude, path);
    assert_eq!(
        run_with_input(&format!("{update_tests} choose -e anagram"), "s").1,
        1
    );
    check_diff_then_restore(&dir, &anagram_diff_start(), path);
}

#[test]
fn changed_test_descriptions_for_one_exercise() {
    let _guard = setup();
    let dir = track_dir();
    let path = "exercises/practice/armstrong-numbers/.meta/tests.toml";
    let renamed = [
        (
            "Single-digit numbers are Armstrong numbers",
            "Single digit numbers are Armstrong numbers",
            "579e8f03-9659-4b85-a1a2-d64350f6b17a",
        ),
        (
            "There are no two-digit Armstrong numbers",
            "There are no 2 digit Armstrong numbers",
            "2d6db9dc-5bf8-4976-a90b-b2c2b9feba60",
        ),
        (
            "Three-digit number that is an Armstrong number",
            "Three digit number that is an Armstrong number",
            "509c087f-e327-4113-a7d2-26a4e9d18283",
        ),
        (
            "Three-digit number that is not an Armstrong number",
            "Three digit number that is not an Armstrong number",
            "7154547d-c2ce-468d-b214-4cb953b870cf",
        ),
        (
            "Four-digit number that is an Armstrong number",
            "Four digit number that is an Armstrong number",
            "6bac5b7b-42e9-4ecb-a8b0-4832229aa103",
        ),
        (
            "Four-digit number that is not an Armstrong number",
            "Four digit number that is not an Armstrong number",
            "eed4b331-af80-45b5-a80b-19c9ea444b2e",
        ),
        (
            "Seven-digit number that is an Armstrong number",
            "Seven digit number that is an Armstrong number",
            "f971ced7-8d68-4758-aea1-d4194900b864",
        ),
        (
            "Seven-digit number that is not an Armstrong number",
            "Seven digit number that is not an Armstrong number",
            "7ee45d52-5d35-4fbd-b6f1-5c8cd8a67f18",
        ),
    ];
    let mut expected = vec![
        HEADER.to_string(),
        "[warn] armstrong-numbers: 8 test case descriptions changed".to_string(),
    ];
    for (old, new, uuid) in renamed {
        expected.push(format!("       - \"{old}\" -> \"{new}\" ({uuid})"));
    }
    expected.push(FOOTER_UNSYNCED_TESTS.to_string());
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    check(
        1,
        &format!("{} -e armstrong-numbers --tests", sync_offline()),
        &lines(&expected),
    );

    // Updating needs no prompt, because no test case is missing.
    check(
        0,
        &format!("{} --tests -e armstrong-numbers", sync_offline_update()),
        &lines(&[
            HEADER,
            "[info] armstrong-numbers: updated 8 test case descriptions",
            "The `armstrong-numbers` exercise has up-to-date tests!",
        ]),
    );
    let mut diff = format!("--- {path}\n+++ {path}\n{TESTS_TOML_HEADER_DIFF}");
    for (old, new, _) in renamed {
        diff.push_str(&format!(
            "-description = \"{old}\"\n+description = \"{new}\"\n"
        ));
    }
    check_diff_then_restore(&dir, &diff, path);
}

#[test]
fn update_tests_for_every_exercise() {
    let _guard = setup();
    let dir = track_dir();
    let update_tests = format!("{} --tests", sync_offline_update());
    let expected = lines(&[
        HEADER,
        "[info] allergies: updated 49 test case descriptions",
        "[info] anagram: included 1 missing test case",
        "[info] armstrong-numbers: updated 8 test case descriptions",
        "[info] atbash-cipher: updated 14 test case descriptions",
        "[info] clock: updated 52 test case descriptions",
        "[info] difference-of-squares: updated 9 test case descriptions",
        "[info] diffie-hellman: included 1 missing test case",
        "[info] grade-school: included 1 missing test case",
        "[info] grains: updated 10 test case descriptions",
        "[info] hamming: included 6 missing test cases",
        "[info] high-scores: included 2 missing test cases",
        "[info] high-scores: updated 5 test case descriptions",
        "[info] isogram: included 1 missing test case",
        "[info] kindergarten-garden: included 8 missing test cases",
        "[info] kindergarten-garden: updated 9 test case descriptions",
        "[info] luhn: included 1 missing test case",
        "[info] perfect-numbers: updated 13 test case descriptions",
        "[info] prime-factors: included 5 missing test cases",
        "[info] queen-attack: updated 12 test case descriptions",
        "[info] react: included 14 missing test cases",
        "[info] resistor-color: updated 3 test case descriptions",
        "[info] roman-numerals: updated 19 test case descriptions",
        "[info] run-length-encoding: updated 13 test case descriptions",
        "[info] scale-generator: updated 17 test case descriptions",
        "[info] triangle: updated 19 test case descriptions",
        "[info] twelve-days: updated 15 test case descriptions",
        FOOTER_SYNCED_TESTS,
    ]);
    check(0, &format!("{update_tests} include"), &expected);
    let expected_diff =
        std::fs::read_to_string(tests_dir().join("expected/sync_tests_include.diff"))
            .unwrap()
            .replace("{header}\n", TESTS_TOML_HEADER_DIFF);
    assert_eq!(git_diff_concise(&dir), expected_diff);

    // Another update performs no changes.
    check(
        0,
        &format!("{update_tests} include"),
        &lines(&[HEADER, FOOTER_SYNCED_TESTS]),
    );

    // A plain `sync` shows that only docs and metadata are unsynced.
    let expected = lines(&[
        HEADER,
        BODY_UNSYNCED_DOCS,
        BODY_UNSYNCED_METADATA,
        FOOTER_UNSYNCED_DOCS,
        FOOTER_UNSYNCED_METADATA,
    ]);
    check(1, &sync_offline(), &expected);
    assert_eq!(git_diff_concise(&dir), expected_diff);
    git_ok(&["-C", &dir, "reset", "--quiet", "--hard"]);
}

#[test]
fn sync_without_offline_updates_the_cache() {
    let _guard = setup();
    let ps = prob_specs_dir();
    git_ok(&["-C", &ps, "checkout", "--quiet", "main"]);
    // Reset local `main` to a previous commit.
    git_ok(&[
        "-C",
        &ps,
        "reset",
        "--quiet",
        "--hard",
        "0eda2318cb5622532e498559255c8fe141c9d07f",
    ]);
    let (_, code) = run(&format!("-t {} sync", track_dir()));
    assert_eq!(code, 1);
    let remotes = git_ok(&["-C", &ps, "remote", "-v"]);
    let remote = remotes
        .lines()
        .find(|l| {
            l.contains("github.com")
                && l.contains("exercism/problem-specifications")
                && l.ends_with("(fetch)")
        })
        .and_then(|l| l.split_whitespace().next())
        .unwrap();
    let upstream = git_ok(&["-C", &ps, "rev-parse", &format!("{remote}/main")]);
    let head = git_ok(&["-C", &ps, "rev-parse", "HEAD"]);
    let main = git_ok(&["-C", &ps, "rev-parse", "main"]);
    // Return the local `main` to the upstream state, even if the sync failed.
    git_ok(&[
        "-C",
        &ps,
        "merge",
        "--quiet",
        "--ff-only",
        &format!("{remote}/main"),
    ]);
    assert_eq!(upstream, head);
    assert_eq!(upstream, main);
}
