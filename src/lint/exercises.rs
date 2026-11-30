//! Checks of the exercise and concept directories.

use super::checks::{Check, JSON_ROOT};
use super::{FileLinter, Linter};
use crate::config::ExerciseKind;
use crate::fs::sorted_subdirs;
use crate::path::{dir_exists, join, join_all};
use serde_json::Value;

fn has_valid_files(
    f: &mut FileLinter,
    data: &Value,
    exercise_dir: &str,
    kind: ExerciseKind,
) -> bool {
    const K: &str = "files";
    if !f.has_object(data, K, true) {
        return false;
    }
    let files = &data[K];
    let example = match kind {
        ExerciseKind::Concept => "exemplar",
        ExerciseKind::Practice => "example",
    };
    let checks = [
        f.has_files(files, "solution", K, exercise_dir, true),
        f.has_files(files, "test", K, exercise_dir, true),
        f.has_files(files, example, K, exercise_dir, true),
        f.has_files(files, "editor", K, exercise_dir, false),
        f.has_files(files, "invalidator", K, exercise_dir, false),
    ];
    checks.iter().all(|&ok| ok)
}

fn is_valid_exercise_config(
    f: &mut FileLinter,
    data: &Value,
    exercise_dir: &str,
    kind: ExerciseKind,
) -> bool {
    use super::checks::Format::{Kebab, Url};
    if !f.is_object(data, JSON_ROOT) {
        return false;
    }
    let is_concept = kind == ExerciseKind::Concept;
    let optional = Check::optional();
    let authors = if is_concept {
        Check::required()
    } else {
        optional
    };
    let checks = [
        f.has_string(data, "blurb", "", Check::required().max_len(350)),
        f.has_string(data, "source", "", optional),
        f.has_string(data, "source_url", "", optional.format(Url)),
        f.has_strings(data, "authors", "", authors.unique()),
        f.has_strings(data, "contributors", "", optional.unique()),
        has_valid_files(f, data, exercise_dir, kind),
        f.has_string(data, "language_versions", "", optional),
        if is_concept {
            f.has_strings(data, "forked_from", "", optional.unique())
        } else {
            f.has_boolean(data, "test_runner", "", false)
        },
        data.get("representer").is_none()
            || (f.has_object(data, "representer", true)
                && f.has_integer(&data["representer"], "version", "representer", 1..=1000)),
        f.has_string(data, "icon", "", optional.format(Kebab)),
    ];
    checks.iter().all(|&ok| ok)
}

/// Checks the `.meta/config.json` file of every exercise of the given kind.
pub fn check_configs(l: &mut Linter, track_dir: &str, kind: ExerciseKind) {
    let exercises_dir = join_all(&[track_dir, "exercises", kind.as_str()]);
    for slug in sorted_subdirs(&exercises_dir) {
        let exercise_dir = join(&exercises_dir, &slug);
        let path = join_all(&[&exercise_dir, ".meta", "config.json"]);
        if let Some(data) = l.parse_json_file(&path, false) {
            is_valid_exercise_config(&mut l.file(&path), &data, &exercise_dir, kind);
        }
    }
}

/// Checks that every exercise of the given kind has the required docs.
pub fn check_docs(l: &mut Linter, track_dir: &str, kind: ExerciseKind) {
    let docs: &[&str] = match kind {
        ExerciseKind::Concept => &[
            ".docs/hints.md",
            ".docs/instructions.md",
            ".docs/introduction.md",
        ],
        ExerciseKind::Practice => &[".docs/instructions.md"],
    };
    l.subdirs_contain(&join_all(&[track_dir, "exercises", kind.as_str()]), docs);
}

fn is_valid_link(f: &mut FileLinter, data: &Value, context: &str) -> bool {
    use super::checks::Format::Url;
    if !f.is_object(data, context) {
        return f.fail(&format!(
            "At least one element of the top-level array is not an object: {data}"
        ));
    }
    let checks = [
        f.has_string(data, "url", context, Check::required().format(Url)),
        f.has_string(data, "description", context, Check::required()),
        f.has_string(data, "icon_url", context, Check::optional().format(Url)),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn check_concept_links(l: &mut Linter, track_dir: &str) {
    let concepts_dir = join(track_dir, "concepts");
    for slug in sorted_subdirs(&concepts_dir) {
        let path = join_all(&[&concepts_dir, &slug, "links.json"]);
        if let Some(data) = l.parse_json_file(&path, true) {
            let check = Check::optional().len(0, usize::MAX);
            l.file(&path)
                .is_array(&data, JSON_ROOT, check, is_valid_link);
        }
    }
}

fn is_valid_concept_config(f: &mut FileLinter, data: &Value) -> bool {
    if !f.is_object(data, JSON_ROOT) {
        return false;
    }
    let checks = [
        f.has_string(data, "blurb", "", Check::required().max_len(350)),
        f.has_strings(data, "authors", "", Check::required().unique()),
        f.has_strings(data, "contributors", "", Check::optional().unique()),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn check_concept_configs(l: &mut Linter, track_dir: &str) {
    let concepts_dir = join(track_dir, "concepts");
    for slug in sorted_subdirs(&concepts_dir) {
        let path = join_all(&[&concepts_dir, &slug, ".meta", "config.json"]);
        if let Some(data) = l.parse_json_file(&path, false) {
            is_valid_concept_config(&mut l.file(&path), &data);
        }
    }
}

pub fn check_concept_docs(l: &mut Linter, track_dir: &str) {
    l.subdirs_contain(
        &join(track_dir, "concepts"),
        &["about.md", "introduction.md"],
    );
}

/// Returns true if the track `config.json` file has `"active": true`.
fn is_active_track(track_dir: &str) -> bool {
    std::fs::read_to_string(join(track_dir, "config.json"))
        .ok()
        .and_then(|c| serde_json::from_str::<Value>(&c).ok())
        .is_some_and(|j| j.get("active") == Some(&Value::Bool(true)))
}

pub fn check_shared_docs(l: &mut Linter, track_dir: &str) {
    l.dir_contains(
        &join_all(&[track_dir, "exercises", "shared", ".docs"]),
        &["help.md", "tests.md"],
    );
}

/// Checks that the `docs` directory has the required files. An active track
/// must also have a `docs/SIGN_UP_SNIPPET.txt` file, which the website shows
/// during sign-up.
pub fn check_track_docs(l: &mut Linter, track_dir: &str) {
    let docs_dir = join(track_dir, "docs");
    let docs = [
        "ABOUT.md",
        "INSTALLATION.md",
        "LEARNING.md",
        "RESOURCES.md",
        "SNIPPET.txt",
        "TESTS.md",
    ];
    l.dir_contains(&docs_dir, &docs);
    if dir_exists(&docs_dir) && is_active_track(track_dir) {
        l.dir_contains(&docs_dir, &["SIGN_UP_SNIPPET.txt"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::track_config::is_valid_practice_exercise;
    use crate::path::{join, join_all};

    fn practice_exercise(uuid: &str, spec_slug: Option<Value>) -> Value {
        let mut s = format!(
            r#"{{"slug": "binary-chop", "name": "Binary Search", "uuid": "{uuid}", "practices": [], "prerequisites": [], "difficulty": 3"#
        );
        if let Some(v) = spec_slug {
            s.push_str(&format!(r#", "problem_specifications_slug": {v}"#));
        }
        s.push('}');
        serde_json::from_str(&s).unwrap()
    }

    #[test]
    fn problem_specifications_slug() {
        let mut l = Linter::default();
        let mut ok = |uuid, v| {
            is_valid_practice_exercise(
                &mut l.file("config.json"),
                &practice_exercise(uuid, v),
                "practice",
            )
        };
        assert!(ok(
            "11111111-1111-4111-8111-111111111111",
            Some(Value::String("binary-search".into()))
        ));
        assert!(ok("22222222-2222-4222-8222-222222222222", None));
        assert!(!ok(
            "33333333-3333-4333-8333-333333333333",
            Some(Value::String("Binary_Search".into()))
        ));
        assert!(!ok(
            "44444444-4444-4444-8444-444444444444",
            Some(Value::from(42))
        ));
    }

    #[test]
    fn track_docs() {
        let dir = std::env::temp_dir().join("configlet_rust_test_lint_track_docs");
        let dir = dir.to_str().unwrap();
        let every = [
            "ABOUT.md",
            "INSTALLATION.md",
            "LEARNING.md",
            "RESOURCES.md",
            "SNIPPET.txt",
            "TESTS.md",
        ];
        let track_docs_ok = |dir: &str| {
            let mut l = Linter::default();
            check_track_docs(&mut l, dir);
            l.errors == 0
        };
        let setup = |config: &str, docs: &[&str]| {
            let _ = std::fs::remove_dir_all(dir);
            std::fs::create_dir_all(join(dir, "docs")).unwrap();
            std::fs::write(join(dir, "config.json"), config).unwrap();
            for doc in docs {
                std::fs::write(join_all(&[dir, "docs", doc]), "").unwrap();
            }
        };
        let active = r#"{"slug": "foo", "active": true}"#;
        setup(active, &[&every[..], &["SIGN_UP_SNIPPET.txt"]].concat());
        assert!(track_docs_ok(dir));
        setup(active, &every);
        assert!(!track_docs_ok(dir));
        setup(r#"{"slug": "foo", "active": false}"#, &every);
        assert!(track_docs_ok(dir));
        setup(r#"{"slug": "foo"}"#, &every);
        assert!(track_docs_ok(dir));
        setup("{", &every);
        assert!(track_docs_ok(dir));
        setup(
            active,
            &[
                "ABOUT.md",
                "INSTALLATION.md",
                "LEARNING.md",
                "RESOURCES.md",
                "TESTS.md",
                "SIGN_UP_SNIPPET.txt",
            ],
        );
        assert!(!track_docs_ok(dir));
        setup(active, &[]);
        std::fs::remove_dir_all(join(dir, "docs")).unwrap();
        assert!(!track_docs_ok(dir));
        let _ = std::fs::remove_dir_all(dir);
    }
}
