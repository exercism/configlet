//! Checks of the exercise and concept directories.

use super::validators::*;
use crate::fs::sorted_subdirs;
use crate::path::{dir_exists, join, join_all};
use serde_json::Value;

fn has_valid_representer(data: &Value, path: &str) -> bool {
    const K: &str = "representer";
    if !data.get(K).is_some() {
        return true;
    }
    has_object(data, K, path, "", true)
        && has_integer(data.get(K).unwrap(), "version", path, K, true, (1, 1000))
}

fn has_valid_files(data: &Value, path: &str, exercise_dir: &str, example_key: &str) -> bool {
    const K: &str = "files";
    if !has_object(data, K, path, "", true) {
        return false;
    }
    let d = data.get(K).unwrap();
    let checks = [
        has_array_of_files(d, "solution", path, K, exercise_dir, true),
        has_array_of_files(d, "test", path, K, exercise_dir, true),
        has_array_of_files(d, example_key, path, K, exercise_dir, true),
        has_array_of_files(d, "editor", path, K, exercise_dir, false),
        has_array_of_files(d, "invalidator", path, K, exercise_dir, false),
    ];
    checks.iter().all(|&ok| ok)
}

fn is_valid_exercise_config(
    data: &Value,
    path: &str,
    exercise_dir: &str,
    is_concept: bool,
) -> bool {
    if !is_object(data, JSON_ROOT, path, "", "") {
        return false;
    }
    let optional = Check {
        required: false,
        ..Check::default()
    };
    let unique = Check {
        unique: true,
        ..Check::default()
    };
    let optional_unique = Check {
        required: false,
        unique: true,
        ..Check::default()
    };
    let checks = [
        has_string(
            data,
            "blurb",
            path,
            "",
            Check {
                max_len: 350,
                ..Check::default()
            },
        ),
        has_string(data, "source", path, "", optional),
        has_string(
            data,
            "source_url",
            path,
            "",
            Check {
                url: true,
                ..optional
            },
        ),
        has_array_of_strings(
            data,
            "authors",
            path,
            "",
            if is_concept { unique } else { optional_unique },
        ),
        has_array_of_strings(data, "contributors", path, "", optional_unique),
        has_valid_files(
            data,
            path,
            exercise_dir,
            if is_concept { "exemplar" } else { "example" },
        ),
        has_string(data, "language_versions", path, "", optional),
        if is_concept {
            has_array_of_strings(data, "forked_from", path, "", optional_unique)
        } else {
            has_boolean(data, "test_runner", path, "", false)
        },
        has_valid_representer(data, path),
        has_string(
            data,
            "icon",
            path,
            "",
            Check {
                kebab: true,
                ..optional
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

/// Checks the `.meta/config.json` file of every exercise of the given kind.
pub fn is_every_exercise_config_valid(track_dir: &str, kind: &str) -> bool {
    let exercises_dir = join_all(&[track_dir, "exercises", kind]);
    let mut ok = true;
    for slug in sorted_subdirs(&exercises_dir) {
        let exercise_dir = join(&exercises_dir, &slug);
        let path = join_all(&[&exercise_dir, ".meta", "config.json"]);
        if !parse_json_file(&path, false).is_some_and(|data| {
            is_valid_exercise_config(&data, &path, &exercise_dir, kind == "concept")
        }) {
            ok = false;
        }
    }
    ok
}

/// Returns true if every exercise of the given kind has the required docs.
pub fn exercise_docs_exist(track_dir: &str, kind: &str) -> bool {
    let docs: &[&str] = if kind == "concept" {
        &[
            ".docs/hints.md",
            ".docs/instructions.md",
            ".docs/introduction.md",
        ]
    } else {
        &[".docs/instructions.md"]
    };
    subdirs_contain(&join_all(&[track_dir, "exercises", kind]), docs)
}

fn is_valid_link(data: &Value, context: &str, path: &str) -> bool {
    if !is_object(data, context, path, "", "") {
        let msg = format!("At least one element of the top-level array is not an object: {data}");
        print_error(&msg, path, "");
        return false;
    }
    let optional_url = Check {
        required: false,
        url: true,
        ..Check::default()
    };
    let checks = [
        has_string(
            data,
            "url",
            path,
            context,
            Check {
                url: true,
                ..Check::default()
            },
        ),
        has_string(data, "description", path, context, Check::default()),
        has_string(data, "icon_url", path, context, optional_url),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn is_every_concept_links_file_valid(track_dir: &str) -> bool {
    let concepts_dir = join(track_dir, "concepts");
    let mut ok = true;
    for slug in sorted_subdirs(&concepts_dir) {
        let path = join_all(&[&concepts_dir, &slug, "links.json"]);
        if !parse_json_file(&path, true).is_some_and(|data| {
            is_array_of(
                &data,
                JSON_ROOT,
                &path,
                is_valid_link,
                false,
                (0, usize::MAX),
                "",
            )
        }) {
            ok = false;
        }
    }
    ok
}

fn is_valid_concept_config(data: &Value, path: &str) -> bool {
    if !is_object(data, JSON_ROOT, path, "", "") {
        return false;
    }
    let checks = [
        has_string(
            data,
            "blurb",
            path,
            "",
            Check {
                max_len: 350,
                ..Check::default()
            },
        ),
        has_array_of_strings(
            data,
            "authors",
            path,
            "",
            Check {
                unique: true,
                ..Check::default()
            },
        ),
        has_array_of_strings(
            data,
            "contributors",
            path,
            "",
            Check {
                required: false,
                unique: true,
                ..Check::default()
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn is_every_concept_config_valid(track_dir: &str) -> bool {
    let concepts_dir = join(track_dir, "concepts");
    let mut ok = true;
    for slug in sorted_subdirs(&concepts_dir) {
        let path = join_all(&[&concepts_dir, &slug, ".meta", "config.json"]);
        if !parse_json_file(&path, false).is_some_and(|data| is_valid_concept_config(&data, &path))
        {
            ok = false;
        }
    }
    ok
}

pub fn concept_docs_exist(track_dir: &str) -> bool {
    subdirs_contain(
        &join(track_dir, "concepts"),
        &["about.md", "introduction.md"],
    )
}

/// Returns true if the track `config.json` file has `"active": true`.
fn is_active_track(track_dir: &str) -> bool {
    std::fs::read_to_string(join(track_dir, "config.json"))
        .ok()
        .and_then(|c| serde_json::from_str::<Value>(&c).ok())
        .is_some_and(|j| {
            matches!(j, Value::Object(_)) && j.get("active") == Some(&Value::Bool(true))
        })
}

pub fn shared_exercise_docs_exist(track_dir: &str) -> bool {
    dir_contains(
        &join_all(&[track_dir, "exercises", "shared", ".docs"]),
        &["help.md", "tests.md"],
    )
}

/// Returns true if the `docs` directory has the required files. An active
/// track must also have a `docs/SIGN_UP_SNIPPET.txt` file, which the website
/// shows during sign-up.
pub fn track_docs_exist(track_dir: &str) -> bool {
    let docs_dir = join(track_dir, "docs");
    let docs = [
        "ABOUT.md",
        "INSTALLATION.md",
        "LEARNING.md",
        "RESOURCES.md",
        "SNIPPET.txt",
        "TESTS.md",
    ];
    let mut ok = dir_contains(&docs_dir, &docs);
    if dir_exists(&docs_dir)
        && is_active_track(track_dir)
        && !dir_contains(&docs_dir, &["SIGN_UP_SNIPPET.txt"])
    {
        ok = false;
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lint::track_config::is_valid_practice_exercise;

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
        let ok = |uuid, v| {
            is_valid_practice_exercise(&practice_exercise(uuid, v), "practice", "config.json")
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
        assert!(track_docs_exist(dir));
        setup(active, &every);
        assert!(!track_docs_exist(dir));
        setup(r#"{"slug": "foo", "active": false}"#, &every);
        assert!(track_docs_exist(dir));
        setup(r#"{"slug": "foo"}"#, &every);
        assert!(track_docs_exist(dir));
        setup("{", &every);
        assert!(track_docs_exist(dir));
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
        assert!(!track_docs_exist(dir));
        setup(active, &[]);
        std::fs::remove_dir_all(join(dir, "docs")).unwrap();
        assert!(!track_docs_exist(dir));
        let _ = std::fs::remove_dir_all(dir);
    }
}
