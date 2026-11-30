//! Checks of the track `config.json` file.

use super::validators::*;
use crate::config::{ConceptExercise, PracticeExercise, Status, TrackConfig};
use crate::log::warn;
use crate::path::join;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const STATUSES: Allowed = Allowed {
    values: &["wip", "beta", "active", "deprecated"],
    description: r#"{"beta", "deprecated", "wip", "active"}"#,
};

fn has_valid_status(data: &Value, path: &str) -> bool {
    if !has_object(data, "status", path, "", true) {
        return false;
    }
    let d = data.get("status").unwrap();
    [
        "concept_exercises",
        "test_runner",
        "representer",
        "analyzer",
    ]
    .map(|key| has_boolean(d, key, path, "status", true))
    .iter()
    .all(|&ok| ok)
}

fn has_valid_online_editor(data: &Value, path: &str) -> bool {
    const K: &str = "online_editor";
    if !has_object(data, K, path, "", true) {
        return false;
    }
    let d = data.get(K).unwrap();
    let styles = Allowed {
        values: &["space", "tab"],
        description: r#"{"tab", "space"}"#,
    };
    let checks = [
        has_string(
            d,
            "indent_style",
            path,
            K,
            Check {
                allowed: Some(styles),
                ..Check::default()
            },
        ),
        has_integer(d, "indent_size", path, K, true, (0, 8)),
        has_string(
            d,
            "highlightjs_language",
            path,
            K,
            Check {
                required: false,
                ..Check::default()
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

fn has_valid_files(data: &Value, path: &str) -> bool {
    const F: &str = "files";
    if !data.get(F).is_some() {
        return true;
    }
    if !has_object(data, F, path, "", false) {
        return false;
    }
    let check = Check {
        unique: true,
        required: false,
        files_pattern: true,
        ..Check::default()
    };
    [
        "solution",
        "test",
        "example",
        "exemplar",
        "editor",
        "invalidator",
    ]
    .map(|key| has_array_of_strings(data.get(F).unwrap(), key, path, F, check))
    .iter()
    .all(|&ok| ok)
}

fn has_valid_test_runner(data: &Value, path: &str) -> bool {
    if !has_object(data, "status", path, "", true)
        || !has_boolean(
            data.get("status").unwrap(),
            "test_runner",
            path,
            "status",
            true,
        )
    {
        return false;
    }
    // Check the `test_runner` object only if `status.test_runner` is `true`.
    if !matches!(
        data.get("status").and_then(|s| s.get("test_runner")),
        Some(Value::Bool(true))
    ) {
        return true;
    }
    has_object(data, "test_runner", path, "", true)
        && has_integer(
            data.get("test_runner").unwrap(),
            "average_run_time",
            path,
            "test_runner",
            true,
            (1, 20),
        )
}

fn slug_check() -> Check {
    Check {
        max_len: 255,
        kebab: true,
        ..Check::default()
    }
}

fn concepts_check() -> Check {
    Check {
        len: (0, usize::MAX),
        kebab: true,
        unique: true,
        ..Check::default()
    }
}

fn status_check() -> Check {
    Check {
        required: false,
        allowed: Some(STATUSES),
        ..Check::default()
    }
}

fn is_valid_concept_exercise(data: &Value, context: &str, path: &str) -> bool {
    if !is_object(data, context, path, "", "") {
        return false;
    }
    let checks = [
        has_string(data, "slug", path, context, slug_check()),
        has_string(
            data,
            "name",
            path,
            context,
            Check {
                max_len: 255,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "uuid",
            path,
            context,
            Check {
                uuid: true,
                ..Check::default()
            },
        ),
        has_array_of_strings(data, "concepts", path, context, concepts_check()),
        has_array_of_strings(data, "prerequisites", path, context, concepts_check()),
        has_string(data, "status", path, context, status_check()),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn is_valid_practice_exercise(data: &Value, context: &str, path: &str) -> bool {
    if !is_object(data, context, path, "", "") {
        return false;
    }
    let checks = [
        has_string(data, "slug", path, context, slug_check()),
        has_string(
            data,
            "name",
            path,
            context,
            Check {
                max_len: 255,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "problem_specifications_slug",
            path,
            context,
            Check {
                required: false,
                ..slug_check()
            },
        ),
        has_string(
            data,
            "uuid",
            path,
            context,
            Check {
                uuid: true,
                ..Check::default()
            },
        ),
        has_integer(data, "difficulty", path, context, true, (1, 10)),
        has_array_of_strings(data, "practices", path, context, concepts_check()),
        has_array_of_strings(data, "prerequisites", path, context, concepts_check()),
        has_string(data, "status", path, context, status_check()),
    ];
    if !checks.iter().all(|&ok| ok) {
        return false;
    }
    if let (Some(Value::String(slug)), Some(status)) = (data.get("slug"), data.get("status"))
        && slug == "hello-world"
        && status.as_str() != Some("active")
    {
        let msg = format!(
            "The hello-world Practice Exercise has a `status` of {}, but for that exercise, either the value \
             must be `active` or the key/value pair must be omitted (which implies `active`)",
            q(status.as_str().unwrap_or_default())
        );
        print_error(&msg, path, "");
        return false;
    }
    true
}

fn has_valid_exercises(data: &Value, path: &str) -> bool {
    const K: &str = "exercises";
    if !has_object(data, K, path, "", true) {
        return false;
    }
    let exercises = data.get(K).unwrap();
    let any_len = (0, usize::MAX);
    let checks = [
        has_array_of(
            exercises,
            "concept",
            path,
            is_valid_concept_exercise,
            K,
            false,
            any_len,
            "",
        ),
        has_array_of(
            exercises,
            "practice",
            path,
            is_valid_practice_exercise,
            K,
            true,
            any_len,
            "",
        ),
        has_array_of_strings(
            exercises,
            "foregone",
            path,
            K,
            Check {
                required: false,
                kebab: true,
                unique: true,
                ..Check::default()
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

fn is_valid_concept(data: &Value, context: &str, path: &str) -> bool {
    if !is_object(data, context, path, "", "") {
        return false;
    }
    let checks = [
        has_string(
            data,
            "uuid",
            path,
            context,
            Check {
                uuid: true,
                ..Check::default()
            },
        ),
        has_string(data, "slug", path, context, slug_check()),
        has_string(
            data,
            "name",
            path,
            context,
            Check {
                max_len: 255,
                ..Check::default()
            },
        ),
        has_valid_analyzer_tags(data, path),
    ];
    checks.iter().all(|&ok| ok)
}

const KEY_FEATURE_ICONS: &[&str] = &[
    "community",
    "concurrency",
    "cross-platform",
    "documentation",
    "dynamically-typed",
    "easy",
    "embeddable",
    "evolving",
    "expressive",
    "extensible",
    "fast",
    "fun",
    "functional",
    "garbage-collected",
    "general-purpose",
    "homoiconic",
    "immutable",
    "interactive",
    "interop",
    "multi-paradigm",
    "portable",
    "powerful",
    "productive",
    "safe",
    "scientific",
    "small",
    "stable",
    "statically-typed",
    "tooling",
    "web",
    "widely-used",
];

fn is_valid_key_feature(data: &Value, context: &str, path: &str) -> bool {
    const ICON: &str = "\
A key feature's `icon` is shown for the feature when presented on the website.
The icon must be chosen from our list of supported icons:
https://exercism.org/docs/building/tracks/icons#h-key-feature-icons
You can choose any icon that you think fits, regardless of its name.

For more information on key features see:
https://exercism.org/docs/building/tracks/config-json#h-key-features";
    const TITLE: &str = "\
A key feature's `title` is a concise header for the key feature.
As little technical jargon as possible should be used.
Its length must be <= 25 and Markdown is not supported.

For more information on key features see:
https://exercism.org/docs/building/tracks/config-json#h-key-features";
    const CONTENT: &str = "\
A key feature's `content` is a description of the key feature.
Its length must be <= 100 and Markdown is not supported.

For more information on key features see:
https://exercism.org/docs/building/tracks/config-json#h-key-features";
    if !is_object(data, context, path, "", "") {
        return false;
    }
    let icons = Allowed {
        values: KEY_FEATURE_ICONS,
        description: "",
    };
    let checks = [
        has_string(
            data,
            "icon",
            path,
            context,
            Check {
                allowed: Some(icons),
                annotation: ICON,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "title",
            path,
            context,
            Check {
                max_len: 25,
                annotation: TITLE,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "content",
            path,
            context,
            Check {
                max_len: 100,
                annotation: CONTENT,
                ..Check::default()
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

const TAGS: &[&str] = &[
    "paradigm/array",
    "paradigm/declarative",
    "paradigm/functional",
    "paradigm/imperative",
    "paradigm/logic",
    "paradigm/object_oriented",
    "paradigm/procedural",
    "paradigm/stack_oriented",
    "typing/static",
    "typing/dynamic",
    "typing/strong",
    "typing/weak",
    "typing/gradual",
    "execution_mode/compiled",
    "execution_mode/interpreted",
    "platform/windows",
    "platform/mac",
    "platform/linux",
    "platform/ios",
    "platform/android",
    "platform/web",
    "runtime/standalone_executable",
    "runtime/language_specific",
    "runtime/clr",
    "runtime/jvm",
    "runtime/beam",
    "runtime/wasmtime",
    "used_for/artificial_intelligence",
    "used_for/backends",
    "used_for/cross_platform_development",
    "used_for/embedded_systems",
    "used_for/financial_systems",
    "used_for/frontends",
    "used_for/games",
    "used_for/guis",
    "used_for/mobile",
    "used_for/robotics",
    "used_for/scientific_calculations",
    "used_for/scripts",
    "used_for/web_development",
];

/// Returns true if `data` passes the first round of checks for a track
/// `config.json` file, which checks the types of the values.
fn satisfies_first_pass(data: &Value, path: &str) -> bool {
    const KEY_FEATURES: &str = "\
The key features succinctly describe the most important features
of the language to promote the language to potential students.
Exactly 6 key features must be specified.

For more information on key features see:
https://exercism.org/docs/building/tracks/config-json#h-key-features";
    const TAGS_ANNOTATION: &str = "\
Tracks are annotated with tags to allow searching for tracks with certain tags.
Tags must be chosen from our list of supported tags.
Tags should be selected based on the general usage of their language.
For more information on tags and the list of supported tags see:
https://exercism.org/docs/building/tracks/config-json#h-tags";
    if !is_object(data, JSON_ROOT, path, "", "") {
        return false;
    }
    let tags = Allowed {
        values: TAGS,
        description: "",
    };
    let checks = [
        has_string(
            data,
            "language",
            path,
            "",
            Check {
                max_len: 255,
                ..Check::default()
            },
        ),
        has_string(data, "slug", path, "", slug_check()),
        has_boolean(data, "active", path, "", true),
        has_string(
            data,
            "blurb",
            path,
            "",
            Check {
                max_len: 400,
                ..Check::default()
            },
        ),
        has_integer(data, "version", path, "", true, (3, 3)),
        has_valid_status(data, path),
        has_valid_online_editor(data, path),
        has_valid_files(data, path),
        has_valid_test_runner(data, path),
        has_valid_exercises(data, path),
        has_array_of(
            data,
            "concepts",
            path,
            is_valid_concept,
            "",
            false,
            (0, usize::MAX),
            "",
        ),
        has_array_of(
            data,
            "key_features",
            path,
            is_valid_key_feature,
            "",
            false,
            (6, 6),
            KEY_FEATURES,
        ),
        has_array_of_strings(
            data,
            "tags",
            path,
            "",
            Check {
                allowed: Some(tags),
                unique: true,
                annotation: TAGS_ANNOTATION,
                ..Check::default()
            },
        ),
    ];
    checks.iter().all(|&ok| ok)
}

/// Appends each item of `items` to `set`, keeping the first occurrence.
fn add_unique(set: &mut Vec<String>, item: &str) {
    if !set.iter().any(|s| s == item) {
        set.push(item.to_string());
    }
}

fn check_practices(exercises: &[PracticeExercise], concept_slugs: &HashSet<&str>, path: &str) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut not_in_concepts = vec![];
    for e in exercises {
        for c in &e.practices {
            *counts.entry(c).or_default() += 1;
            if !concept_slugs.contains(c.as_str()) {
                add_unique(&mut not_in_concepts, c);
            }
        }
    }
    if !not_in_concepts.is_empty() {
        let msg = format!(
            "The following concepts exist in the `practices` array of a Practice Exercise in {}, \
             but do not exist in the top-level `concepts` array",
            q(path)
        );
        warn(&msg, &not_in_concepts.join("\n"), true);
    }
    for (c, count) in counts {
        if count > 10 {
            let msg = format!(
                "The Concept {} appears {count} times in the `practices` arrays of user-facing Practice \
                 Exercises, but can only appear at most 10 times",
                q(c)
            );
            warn(&format!("{msg}:"), path, true);
        }
    }
}

/// Checks the `concepts` of each user-facing Concept Exercise. Returns the
/// concepts taught by those exercises.
fn check_exercise_concepts<'a>(
    exercises: &'a [ConceptExercise],
    concept_slugs: &HashSet<&str>,
    ok: &mut bool,
    path: &str,
) -> HashSet<&'a str> {
    let mut taught = HashSet::new();
    for e in exercises.iter().filter(|e| e.status.is_visible()) {
        for c in &e.concepts {
            if !taught.insert(c.as_str()) {
                let msg = format!(
                    "The Concept Exercise {} has {} in its `concepts`, but that concept appears in the \
                     `concepts` of another Concept Exercise",
                    q(&e.slug),
                    q(c)
                );
                print_error(&msg, path, "");
                *ok = false;
            }
            if !concept_slugs.contains(c.as_str()) {
                let msg = format!(
                    "The Concept Exercise {} has {} in its `concepts`, which is not a `slug` in the \
                     top-level `concepts` array",
                    q(&e.slug),
                    q(c)
                );
                print_error(&msg, path, "");
                *ok = false;
            }
        }
    }
    taught
}

/// Prints an error and returns true if following the prerequisites of
/// `concept` leads to a cycle.
fn check_for_cycle(
    prereqs_by_concept: &HashMap<&str, Vec<&str>>,
    concept: &str,
    prereq_path: &mut Vec<String>,
    slug: &str,
    path: &str,
) -> bool {
    if prereq_path.iter().any(|c| c == concept) {
        let mut cycle = prereq_path.clone();
        cycle.push(concept.to_string());
        let mut formatted = format!("{} depends on {}", q(&cycle[0]), q(&cycle[1]));
        for c in &cycle[2..] {
            formatted.push_str(&format!(", which depends on {}", q(c)));
        }
        let msg = format!(
            "The Concept Exercise {} has a cycle in its `prerequisites`: {formatted} forming a cycle",
            q(slug)
        );
        print_error(&msg, path, "");
        return true;
    }
    let Some(prereqs) = prereqs_by_concept.get(concept) else {
        return false;
    };
    prereq_path.push(concept.to_string());
    let had_cycle = prereqs
        .iter()
        .any(|p| check_for_cycle(prereqs_by_concept, p, prereq_path, slug, path));
    prereq_path.pop();
    had_cycle
}

fn check_concept_exercise_prerequisites(
    exercises: &[ConceptExercise],
    concept_slugs: &HashSet<&str>,
    taught: &HashSet<&str>,
    ok: &mut bool,
    path: &str,
) {
    let mut prereqs_by_concept: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut fail = |msg: String| {
        print_error(&msg, path, "");
        *ok = false;
    };
    for e in exercises.iter().filter(|e| e.status.is_visible()) {
        for c in &e.concepts {
            prereqs_by_concept.entry(c).or_default();
        }
        for prereq in &e.prerequisites {
            for c in &e.concepts {
                prereqs_by_concept.get_mut(c.as_str()).unwrap().push(prereq);
            }
            let start = format!("The Concept Exercise {} has {} in", q(&e.slug), q(prereq));
            if e.concepts.contains(prereq) {
                fail(format!(
                    "{start} both its `prerequisites` and its `concepts`"
                ));
            } else if !taught.contains(prereq.as_str()) {
                fail(format!(
                    "{start} its `prerequisites`, which is not in the `concepts` array of any other \
                     user-facing Concept Exercise"
                ));
            }
            if !concept_slugs.contains(prereq.as_str()) {
                fail(format!(
                    "{start} its `prerequisites`, which is not a `slug` in the top-level `concepts` array"
                ));
            }
        }
    }
    for e in exercises.iter().filter(|e| e.status.is_visible()) {
        for c in &e.concepts {
            if check_for_cycle(&prereqs_by_concept, c, &mut vec![], &e.slug, path) {
                *ok = false;
                break;
            }
        }
    }
}

fn check_practice_exercise_prerequisites(
    exercises: &[PracticeExercise],
    concept_slugs: &HashSet<&str>,
    taught: &HashSet<&str>,
    path: &str,
) {
    let mut not_taught = vec![];
    let mut not_in_concepts = vec![];
    for e in exercises.iter().filter(|e| e.status.is_visible()) {
        for prereq in &e.prerequisites {
            if !taught.contains(prereq.as_str()) {
                add_unique(&mut not_taught, prereq);
            }
            if !concept_slugs.contains(prereq.as_str()) {
                add_unique(&mut not_in_concepts, prereq);
            }
        }
    }
    let start = format!(
        "The following concepts exist in the `prerequisites` array of a Practice Exercise in {}, but",
        q(path)
    );
    if !not_taught.is_empty() {
        let msg =
            format!("{start} are not in the `concepts` array of any user-facing Concept Exercise");
        warn(&msg, &not_taught.join("\n"), true);
    }
    if !not_in_concepts.is_empty() {
        let msg = format!("{start} do not exist in the top-level `concepts` array");
        warn(&msg, &not_in_concepts.join("\n"), true);
    }
}

/// Returns the error text for an exercise with a status-related `problem`.
fn status_msg(kind: &str, slug: &str, status: Status, problem: &str) -> String {
    let status_str = match status {
        Status::Missing => {
            "is user-facing (because a missing `status` key implies `active`)".to_string()
        }
        Status::Deprecated => "has a `status` of `deprecated`".to_string(),
        s => format!(
            "is user-facing (because its `status` key has the value {})",
            q(s.as_str())
        ),
    };
    format!("The {kind} {} {status_str}, but has {problem}", q(slug))
}

/// Checks the `prerequisites` and `concepts` (or `practices`) of each
/// exercise, according to its status.
fn check_status_arrays(
    kind: &str,
    exercises: &[(&str, Status, &[String], &[String])],
    ok: &mut bool,
    path: &str,
) {
    let is_concept = kind == "Concept Exercise";
    let arrays = if is_concept { "concepts" } else { "practices" };
    let mut fail = |msg: String| {
        print_error(&msg, path, "");
        *ok = false;
    };
    let mut empty_prereqs = vec![];
    for &(slug, status, concepts, prereqs) in exercises {
        match status {
            Status::Wip => (),
            Status::Deprecated => {
                if !concepts.is_empty() {
                    fail(status_msg(
                        kind,
                        slug,
                        status,
                        &format!("a non-empty array of `{arrays}`"),
                    ));
                }
                if !prereqs.is_empty() {
                    fail(status_msg(
                        kind,
                        slug,
                        status,
                        "a non-empty array of `prerequisites`",
                    ));
                }
            }
            _ if is_concept => {
                if concepts.is_empty() {
                    fail(status_msg(
                        kind,
                        slug,
                        status,
                        &format!("an empty array of `{arrays}`"),
                    ));
                }
                if prereqs.is_empty() {
                    empty_prereqs.push(q(slug));
                }
            }
            _ => {
                if slug == "hello-world" && !prereqs.is_empty() {
                    fail("The Practice Exercise `hello-world` must have an empty array of `prerequisites`".into());
                }
            }
        }
    }
    if empty_prereqs.len() >= 2 {
        fail(format!(
            "The Concept Exercises {} each have an empty array of `prerequisites`, but only one Concept \
             Exercise is allowed to have that",
            empty_prereqs.join(", ")
        ));
    }
}

fn check_slugs_and_foregone(t: &TrackConfig, ok: &mut bool, path: &str) {
    let mut fail = |msg: String| {
        print_error(&msg, path, "");
        *ok = false;
    };
    let mut concept_slugs = BTreeSet::new();
    for e in &t.exercises.concept {
        if !concept_slugs.insert(e.slug.as_str()) {
            fail(format!(
                "There is more than one Concept Exercise with the slug {}",
                q(&e.slug)
            ));
        }
    }
    let mut practice_slugs = HashSet::new();
    for e in &t.exercises.practice {
        if !practice_slugs.insert(e.slug.as_str()) {
            fail(format!(
                "There is more than one Practice Exercise with the slug {}",
                q(&e.slug)
            ));
        }
    }
    for slug in concept_slugs.iter().filter(|s| practice_slugs.contains(*s)) {
        fail(format!(
            "The slug {} is used for both a Concept Exercise and a Practice Exercise, but must only appear once on the track",
            q(slug)
        ));
    }
    if !practice_slugs.contains("hello-world") {
        fail("There must be a Practice Exercise with the slug `hello-world`".into());
    }
    for slug in &t.exercises.foregone {
        if concept_slugs.contains(slug.as_str()) || practice_slugs.contains(slug.as_str()) {
            fail(format!(
                "The `exercises.foregone` array contains the slug {}, but there is an implemented exercise with that slug",
                q(slug)
            ));
        }
    }
}

fn check_file_patterns_overlap(t: &TrackConfig, ok: &mut bool, path: &str) {
    let f = &t.files;
    let patterns: HashMap<&str, &Vec<String>> = HashMap::from([
        ("solution", &f.solution),
        ("test", &f.test),
        ("exemplar", &f.exemplar),
        ("example", &f.example),
        ("editor", &f.editor),
        ("invalidator", &f.invalidator),
    ]);
    let pairs = [
        ("solution", "test"),
        ("solution", "example"),
        ("solution", "exemplar"),
        ("solution", "editor"),
        ("solution", "invalidator"),
        ("test", "example"),
        ("test", "exemplar"),
        ("test", "editor"),
        ("test", "invalidator"),
        ("editor", "example"),
        ("editor", "exemplar"),
        ("editor", "invalidator"),
        ("invalidator", "example"),
        ("invalidator", "exemplar"),
    ];
    for (key1, key2) in pairs {
        // These tracks write solutions and tests in the same file.
        if (key1, key2) == ("solution", "test") && ["d", "plsql"].contains(&t.slug.as_str()) {
            continue;
        }
        let first: BTreeSet<&String> = patterns[key1].iter().collect();
        for pattern in patterns[key2]
            .iter()
            .collect::<BTreeSet<_>>()
            .intersection(&first)
        {
            let msg = format!(
                "The values in the `files.{key1}` and `files.{key2}` keys must not overlap, but the {} value appears in both",
                q(pattern)
            );
            print_error(&msg, path, "");
            *ok = false;
        }
    }
}

/// Performs the checks that involve more than one value, after decoding the
/// track config.
fn satisfies_second_pass(contents: &str, path: &str) -> bool {
    let t = TrackConfig::from_contents(contents);
    let mut ok = true;
    let concept_slugs: HashSet<&str> = t.concepts.iter().map(|c| c.slug.as_str()).collect();
    check_practices(&t.exercises.practice, &concept_slugs, path);
    let taught = check_exercise_concepts(&t.exercises.concept, &concept_slugs, &mut ok, path);
    check_concept_exercise_prerequisites(
        &t.exercises.concept,
        &concept_slugs,
        &taught,
        &mut ok,
        path,
    );
    check_practice_exercise_prerequisites(&t.exercises.practice, &concept_slugs, &taught, path);
    let concept: Vec<_> = t
        .exercises
        .concept
        .iter()
        .map(|e| {
            (
                e.slug.as_str(),
                e.status,
                &e.concepts[..],
                &e.prerequisites[..],
            )
        })
        .collect();
    check_status_arrays("Concept Exercise", &concept, &mut ok, path);
    let practice: Vec<_> = t
        .exercises
        .practice
        .iter()
        .map(|e| {
            (
                e.slug.as_str(),
                e.status,
                &e.practices[..],
                &e.prerequisites[..],
            )
        })
        .collect();
    check_status_arrays("Practice Exercise", &practice, &mut ok, path);
    check_slugs_and_foregone(&t, &mut ok, path);
    check_file_patterns_overlap(&t, &mut ok, path);
    ok
}

/// Returns the non-empty string `slug` values of the objects in the array at
/// `data[key1][key2]` (or at `data[key1]` if `key2` is empty).
fn slugs_in(data: &Value, keys: &[&str]) -> BTreeSet<String> {
    let mut v = data;
    for key in keys {
        match v.get(key) {
            Some(next) => v = next,
            None => return BTreeSet::new(),
        }
    }
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| match e.get("slug") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        })
        .collect()
}

/// Checks that the exercise and concept directories match the slugs in the
/// track config.
fn check_dirs_in_sync(track_dir: &str, data: &Value, ok: &mut bool, path: &str) {
    let mut fail = |msg: String| {
        print_error(&msg, path, "");
        *ok = false;
    };
    for kind in ["concept", "practice"] {
        let slugs = slugs_in(data, &["exercises", kind]);
        let dir = crate::path::join_all(&[track_dir, "exercises", kind]);
        let dir_slugs: BTreeSet<String> = crate::fs::sorted_subdirs(&dir).into_iter().collect();
        for slug in dir_slugs.difference(&slugs) {
            fail(format!(
                "{} contains a directory named {}, which is not a `slug` in the array of {kind} exercises. \
                 Please add the exercise to that array. If the exercise is not ready to be shown on the \
                 website, please set its `status` value to \"wip\"",
                q(&dir),
                q(slug)
            ));
        }
        for slug in slugs.difference(&dir_slugs) {
            fail(format!(
                "The {} {kind} exercise is missing its required files. Please create the {} directory with \
                 its required files",
                q(slug),
                q(&join(&dir, slug))
            ));
        }
    }
    let slugs = slugs_in(data, &["concepts"]);
    let dir = join(track_dir, "concepts");
    let dir_slugs: BTreeSet<String> = crate::fs::sorted_subdirs(&dir).into_iter().collect();
    for slug in dir_slugs.difference(&slugs) {
        fail(format!(
            "{} contains a directory named {}, which is not a `slug` in the concepts array. Please add the \
             concept to that array",
            q(&dir),
            q(slug)
        ));
    }
    for slug in slugs.difference(&dir_slugs) {
        fail(format!(
            "The {} concept is missing its required files. Please create the {} directory with its required files",
            q(slug),
            q(&join(&dir, slug))
        ));
    }
}

pub fn is_track_config_valid(track_dir: &str) -> bool {
    let path = join(track_dir, "config.json");
    let data = parse_json_file(&path, false);
    let mut ok = data
        .as_ref()
        .is_some_and(|d| satisfies_first_pass(d, &path));
    // Perform the second pass only if the track passes every previous check.
    if ok {
        ok = satisfies_second_pass(&crate::fs::read(&path), &path);
    }
    if let Some(data) = &data {
        check_dirs_in_sync(track_dir, data, &mut ok, &path);
    }
    ok
}
