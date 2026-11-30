//! Checks of the track `config.json` file.

use super::checks::Format::{FilesPattern, Kebab, OneOf, Uuid};
use super::checks::{Allowed, Check, JSON_ROOT, q};
use super::{FileLinter, Linter};
use crate::config::{ConceptExercise, ExerciseKind, PracticeExercise, Status, TrackConfig};
use crate::error::Result;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

const STATUS: Check = Check::optional().format(OneOf(Allowed {
    values: &["wip", "beta", "active", "deprecated"],
    description: r#"{"beta", "deprecated", "wip", "active"}"#,
}));
const SLUG: Check = Check::required().max_len(255).format(Kebab);
const NAME: Check = Check::required().max_len(255);
const UUID: Check = Check::required().format(Uuid);
const CONCEPTS: Check = Check::required().len(0, usize::MAX).format(Kebab).unique();

fn has_valid_status(f: &mut FileLinter, data: &Value) -> bool {
    if !f.has_object(data, "status", true) {
        return false;
    }
    let checks = [
        "concept_exercises",
        "test_runner",
        "representer",
        "analyzer",
    ]
    .map(|key| f.has_boolean(&data["status"], key, "status", true));
    checks.iter().all(|&ok| ok)
}

fn has_valid_online_editor(f: &mut FileLinter, data: &Value) -> bool {
    const K: &str = "online_editor";
    if !f.has_object(data, K, true) {
        return false;
    }
    let styles = OneOf(Allowed {
        values: &["space", "tab"],
        description: r#"{"tab", "space"}"#,
    });
    let editor = &data[K];
    let checks = [
        f.has_string(editor, "indent_style", K, Check::required().format(styles)),
        f.has_integer(editor, "indent_size", K, 0..=8),
        f.has_string(editor, "highlightjs_language", K, Check::optional()),
    ];
    checks.iter().all(|&ok| ok)
}

fn has_valid_files(f: &mut FileLinter, data: &Value) -> bool {
    const K: &str = "files";
    if data.get(K).is_none() {
        return true;
    }
    if !f.has_object(data, K, false) {
        return false;
    }
    let check = Check::optional().unique().format(FilesPattern);
    let checks = [
        "solution",
        "test",
        "example",
        "exemplar",
        "editor",
        "invalidator",
    ]
    .map(|key| f.has_strings(&data[K], key, K, check));
    checks.iter().all(|&ok| ok)
}

fn has_valid_test_runner(f: &mut FileLinter, data: &Value) -> bool {
    if !f.has_object(data, "status", true)
        || !f.has_boolean(&data["status"], "test_runner", "status", true)
    {
        return false;
    }
    // Check the `test_runner` object only if `status.test_runner` is `true`.
    data["status"]["test_runner"] != Value::Bool(true)
        || (f.has_object(data, "test_runner", true)
            && f.has_integer(
                &data["test_runner"],
                "average_run_time",
                "test_runner",
                1..=20,
            ))
}

fn is_valid_concept_exercise(f: &mut FileLinter, data: &Value, context: &str) -> bool {
    if !f.is_object(data, context) {
        return false;
    }
    let checks = [
        f.has_string(data, "slug", context, SLUG),
        f.has_string(data, "name", context, NAME),
        f.has_string(data, "uuid", context, UUID),
        f.has_strings(data, "concepts", context, CONCEPTS),
        f.has_strings(data, "prerequisites", context, CONCEPTS),
        f.has_string(data, "status", context, STATUS),
    ];
    checks.iter().all(|&ok| ok)
}

pub fn is_valid_practice_exercise(f: &mut FileLinter, data: &Value, context: &str) -> bool {
    if !f.is_object(data, context) {
        return false;
    }
    let spec_slug = Check::optional().max_len(255).format(Kebab);
    let checks = [
        f.has_string(data, "slug", context, SLUG),
        f.has_string(data, "name", context, NAME),
        f.has_string(data, "problem_specifications_slug", context, spec_slug),
        f.has_string(data, "uuid", context, UUID),
        f.has_integer(data, "difficulty", context, 1..=10),
        f.has_strings(data, "practices", context, CONCEPTS),
        f.has_strings(data, "prerequisites", context, CONCEPTS),
        f.has_string(data, "status", context, STATUS),
    ];
    if !checks.iter().all(|&ok| ok) {
        return false;
    }
    match data.get("status") {
        Some(status) if data["slug"] == "hello-world" && status != "active" => f.fail(&format!(
            "The hello-world Practice Exercise has a `status` of {}, but for that exercise, either the value \
             must be `active` or the key/value pair must be omitted (which implies `active`)",
            q(status.as_str().unwrap_or_default())
        )),
        _ => true,
    }
}

fn has_valid_exercises(f: &mut FileLinter, data: &Value) -> bool {
    const K: &str = "exercises";
    if !f.has_object(data, K, true) {
        return false;
    }
    let exercises = &data[K];
    let any_len = Check::required().len(0, usize::MAX);
    let foregone = Check::optional().format(Kebab).unique();
    let checks = [
        f.has_array(
            exercises,
            "concept",
            K,
            Check::optional().len(0, usize::MAX),
            is_valid_concept_exercise,
        ),
        f.has_array(
            exercises,
            "practice",
            K,
            any_len,
            is_valid_practice_exercise,
        ),
        f.has_strings(exercises, "foregone", K, foregone),
    ];
    checks.iter().all(|&ok| ok)
}

fn is_valid_concept(f: &mut FileLinter, data: &Value, context: &str) -> bool {
    if !f.is_object(data, context) {
        return false;
    }
    let checks = [
        f.has_string(data, "uuid", context, UUID),
        f.has_string(data, "slug", context, SLUG),
        f.has_string(data, "name", context, NAME),
        f.has_valid_analyzer_tags(data),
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

fn is_valid_key_feature(f: &mut FileLinter, data: &Value, context: &str) -> bool {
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
    if !f.is_object(data, context) {
        return false;
    }
    let icons = OneOf(Allowed {
        values: KEY_FEATURE_ICONS,
        description: "",
    });
    let checks = [
        f.has_string(
            data,
            "icon",
            context,
            Check::required().format(icons).annotation(ICON),
        ),
        f.has_string(
            data,
            "title",
            context,
            Check::required().max_len(25).annotation(TITLE),
        ),
        f.has_string(
            data,
            "content",
            context,
            Check::required().max_len(100).annotation(CONTENT),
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
fn satisfies_first_pass(f: &mut FileLinter, data: &Value) -> bool {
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
    if !f.is_object(data, JSON_ROOT) {
        return false;
    }
    let tags = OneOf(Allowed {
        values: TAGS,
        description: "",
    });
    let key_features = Check::optional().len(6, 6).annotation(KEY_FEATURES);
    let checks = [
        f.has_string(data, "language", "", Check::required().max_len(255)),
        f.has_string(data, "slug", "", SLUG),
        f.has_boolean(data, "active", "", true),
        f.has_string(data, "blurb", "", Check::required().max_len(400)),
        f.has_integer(data, "version", "", 3..=3),
        has_valid_status(f, data),
        has_valid_online_editor(f, data),
        has_valid_files(f, data),
        has_valid_test_runner(f, data),
        has_valid_exercises(f, data),
        f.has_array(
            data,
            "concepts",
            "",
            Check::optional().len(0, usize::MAX),
            is_valid_concept,
        ),
        f.has_array(data, "key_features", "", key_features, is_valid_key_feature),
        f.has_strings(
            data,
            "tags",
            "",
            Check::required()
                .format(tags)
                .unique()
                .annotation(TAGS_ANNOTATION),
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

fn check_practices(
    f: &mut FileLinter,
    exercises: &[PracticeExercise],
    concept_slugs: &HashSet<&str>,
) {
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
            q(&f.path.display().to_string())
        );
        f.warn(&msg, &not_in_concepts.join("\n"));
    }
    for (c, count) in counts {
        if count > 10 {
            let msg = format!(
                "The Concept {} appears {count} times in the `practices` arrays of user-facing Practice \
                 Exercises, but can only appear at most 10 times",
                q(c)
            );
            let path = f.path.display().to_string();
            f.warn(&format!("{msg}:"), &path);
        }
    }
}

/// Checks the `concepts` of each user-facing Concept Exercise. Returns the
/// concepts taught by those exercises.
fn check_exercise_concepts<'a>(
    f: &mut FileLinter,
    exercises: &'a [ConceptExercise],
    concept_slugs: &HashSet<&str>,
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
                f.fail(&msg);
            }
            if !concept_slugs.contains(c.as_str()) {
                let msg = format!(
                    "The Concept Exercise {} has {} in its `concepts`, which is not a `slug` in the \
                     top-level `concepts` array",
                    q(&e.slug),
                    q(c)
                );
                f.fail(&msg);
            }
        }
    }
    taught
}

/// Prints an error and returns true if following the prerequisites of
/// `concept` leads to a cycle.
fn check_for_cycle(
    f: &mut FileLinter,
    prereqs_by_concept: &HashMap<&str, Vec<&str>>,
    concept: &str,
    prereq_path: &mut Vec<String>,
    slug: &str,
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
        f.fail(&msg);
        return true;
    }
    let Some(prereqs) = prereqs_by_concept.get(concept) else {
        return false;
    };
    prereq_path.push(concept.to_string());
    let had_cycle = prereqs
        .iter()
        .any(|p| check_for_cycle(f, prereqs_by_concept, p, prereq_path, slug));
    prereq_path.pop();
    had_cycle
}

fn check_concept_exercise_prerequisites(
    f: &mut FileLinter,
    exercises: &[ConceptExercise],
    concept_slugs: &HashSet<&str>,
    taught: &HashSet<&str>,
) {
    let mut prereqs_by_concept: HashMap<&str, Vec<&str>> = HashMap::new();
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
                f.fail(&format!(
                    "{start} both its `prerequisites` and its `concepts`"
                ));
            } else if !taught.contains(prereq.as_str()) {
                f.fail(&format!(
                    "{start} its `prerequisites`, which is not in the `concepts` array of any other \
                     user-facing Concept Exercise"
                ));
            }
            if !concept_slugs.contains(prereq.as_str()) {
                f.fail(&format!(
                    "{start} its `prerequisites`, which is not a `slug` in the top-level `concepts` array"
                ));
            }
        }
    }
    for e in exercises.iter().filter(|e| e.status.is_visible()) {
        for c in &e.concepts {
            if check_for_cycle(f, &prereqs_by_concept, c, &mut vec![], &e.slug) {
                break;
            }
        }
    }
}

fn check_practice_exercise_prerequisites(
    f: &mut FileLinter,
    exercises: &[PracticeExercise],
    concept_slugs: &HashSet<&str>,
    taught: &HashSet<&str>,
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
        q(&f.path.display().to_string())
    );
    if !not_taught.is_empty() {
        let msg =
            format!("{start} are not in the `concepts` array of any user-facing Concept Exercise");
        f.warn(&msg, &not_taught.join("\n"));
    }
    if !not_in_concepts.is_empty() {
        let msg = format!("{start} do not exist in the top-level `concepts` array");
        f.warn(&msg, &not_in_concepts.join("\n"));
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
    f: &mut FileLinter,
    kind: &str,
    exercises: &[(&str, Status, &[String], &[String])],
) {
    let is_concept = kind == "Concept Exercise";
    let arrays = if is_concept { "concepts" } else { "practices" };
    let mut empty_prereqs = vec![];
    for &(slug, status, concepts, prereqs) in exercises {
        match status {
            Status::Wip => (),
            Status::Deprecated => {
                if !concepts.is_empty() {
                    f.fail(&status_msg(
                        kind,
                        slug,
                        status,
                        &format!("a non-empty array of `{arrays}`"),
                    ));
                }
                if !prereqs.is_empty() {
                    f.fail(&status_msg(
                        kind,
                        slug,
                        status,
                        "a non-empty array of `prerequisites`",
                    ));
                }
            }
            _ if is_concept => {
                if concepts.is_empty() {
                    f.fail(&status_msg(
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
                    f.fail("The Practice Exercise `hello-world` must have an empty array of `prerequisites`");
                }
            }
        }
    }
    if empty_prereqs.len() >= 2 {
        f.fail(&format!(
            "The Concept Exercises {} each have an empty array of `prerequisites`, but only one Concept \
             Exercise is allowed to have that",
            empty_prereqs.join(", ")
        ));
    }
}

fn check_slugs_and_foregone(f: &mut FileLinter, t: &TrackConfig) {
    let mut concept_slugs = BTreeSet::new();
    for e in &t.exercises.concept {
        if !concept_slugs.insert(e.slug.as_str()) {
            f.fail(&format!(
                "There is more than one Concept Exercise with the slug {}",
                q(&e.slug)
            ));
        }
    }
    let mut practice_slugs = HashSet::new();
    for e in &t.exercises.practice {
        if !practice_slugs.insert(e.slug.as_str()) {
            f.fail(&format!(
                "There is more than one Practice Exercise with the slug {}",
                q(&e.slug)
            ));
        }
    }
    for slug in concept_slugs.iter().filter(|s| practice_slugs.contains(*s)) {
        f.fail(&format!(
            "The slug {} is used for both a Concept Exercise and a Practice Exercise, but must only appear once on the track",
            q(slug)
        ));
    }
    if !practice_slugs.contains("hello-world") {
        f.fail("There must be a Practice Exercise with the slug `hello-world`");
    }
    for slug in &t.exercises.foregone {
        if concept_slugs.contains(slug.as_str()) || practice_slugs.contains(slug.as_str()) {
            f.fail(&format!(
                "The `exercises.foregone` array contains the slug {}, but there is an implemented exercise with that slug",
                q(slug)
            ));
        }
    }
}

fn check_file_patterns_overlap(f: &mut FileLinter, t: &TrackConfig) {
    let p = &t.files;
    let patterns: HashMap<&str, &Vec<String>> = HashMap::from([
        ("solution", &p.solution),
        ("test", &p.test),
        ("exemplar", &p.exemplar),
        ("example", &p.example),
        ("editor", &p.editor),
        ("invalidator", &p.invalidator),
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
            f.fail(&msg);
        }
    }
}

/// Performs the checks that involve more than one value, after decoding the
/// track config.
fn check_second_pass(f: &mut FileLinter, contents: &str) -> Result {
    let t = TrackConfig::from_contents(contents)?;
    let concept_slugs: HashSet<&str> = t.concepts.iter().map(|c| c.slug.as_str()).collect();
    let (concept, practice) = (&t.exercises.concept, &t.exercises.practice);
    check_practices(f, practice, &concept_slugs);
    let taught = check_exercise_concepts(f, concept, &concept_slugs);
    check_concept_exercise_prerequisites(f, concept, &concept_slugs, &taught);
    check_practice_exercise_prerequisites(f, practice, &concept_slugs, &taught);
    let concept: Vec<_> = concept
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
    check_status_arrays(f, "Concept Exercise", &concept);
    let practice: Vec<_> = practice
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
    check_status_arrays(f, "Practice Exercise", &practice);
    check_slugs_and_foregone(f, &t);
    check_file_patterns_overlap(f, &t);
    Ok(())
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
fn check_dirs_in_sync(f: &mut FileLinter, track_dir: &Path, data: &Value) {
    let qp = |p: &Path| q(&p.display().to_string());
    for kind in [ExerciseKind::Concept, ExerciseKind::Practice] {
        let kind = kind.as_str();
        let slugs = slugs_in(data, &["exercises", kind]);
        let dir = track_dir.join("exercises").join(kind);
        let dir_slugs: BTreeSet<String> = crate::fs::sorted_subdirs(&dir).into_iter().collect();
        for slug in dir_slugs.difference(&slugs) {
            f.fail(&format!(
                "{} contains a directory named {}, which is not a `slug` in the array of {kind} exercises. \
                 Please add the exercise to that array. If the exercise is not ready to be shown on the \
                 website, please set its `status` value to \"wip\"",
                qp(&dir),
                q(slug)
            ));
        }
        for slug in slugs.difference(&dir_slugs) {
            f.fail(&format!(
                "The {} {kind} exercise is missing its required files. Please create the {} directory with \
                 its required files",
                q(slug),
                qp(&dir.join(slug))
            ));
        }
    }
    let slugs = slugs_in(data, &["concepts"]);
    let dir = track_dir.join("concepts");
    let dir_slugs: BTreeSet<String> = crate::fs::sorted_subdirs(&dir).into_iter().collect();
    for slug in dir_slugs.difference(&slugs) {
        f.fail(&format!(
            "{} contains a directory named {}, which is not a `slug` in the concepts array. Please add the \
             concept to that array",
            qp(&dir),
            q(slug)
        ));
    }
    for slug in slugs.difference(&dir_slugs) {
        f.fail(&format!(
            "The {} concept is missing its required files. Please create the {} directory with its required files",
            q(slug),
            qp(&dir.join(slug))
        ));
    }
}

pub fn check(l: &mut Linter, track_dir: &Path) -> Result {
    let path = track_dir.join("config.json");
    let Some(data) = l.parse_json_file(&path, false)? else {
        return Ok(());
    };
    let f = &mut l.file(&path);
    // Perform the second pass only if the track passes the first.
    if satisfies_first_pass(f, &data) {
        check_second_pass(f, &crate::fs::read(&path)?)?;
    }
    check_dirs_in_sync(f, track_dir, &data);
    Ok(())
}
