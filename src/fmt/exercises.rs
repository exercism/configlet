//! Writing an exercise `.meta/config.json` file.

use crate::pretty::*;
use crate::types::{ExerciseConfig, ExerciseConfigKey, ExerciseFiles, ExerciseKind, FilesKey};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PrettyMode {
    /// Keep the original key order, adding any missing required keys.
    Sync,
    /// Use the canonical key order, omitting optional keys with empty values.
    Fmt,
}

fn insert_after(keys: &mut Vec<FilesKey>, after: FilesKey, key: FilesKey) {
    let i = keys.iter().position(|&k| k == after).map_or(0, |i| i + 1);
    keys.insert(i, key);
}

fn files_key_order(files: &ExerciseFiles, kind: ExerciseKind, mode: PrettyMode) -> Vec<FilesKey> {
    use FilesKey::*;
    let ex = if kind == ExerciseKind::Concept {
        Exemplar
    } else {
        Example
    };
    if mode == PrettyMode::Fmt || files.original_key_order.is_empty() {
        let mut keys = vec![Solution, Test, ex];
        if !files.editor.is_empty() {
            keys.push(Editor);
        }
        if !files.invalidator.is_empty() {
            keys.push(Invalidator);
        }
        return keys;
    }
    let mut keys = files.original_key_order.clone();
    if !keys.contains(&Solution) {
        keys.insert(0, Solution);
    }
    if !keys.contains(&Test) {
        insert_after(&mut keys, Solution, Test);
    }
    if !keys.contains(&ex) {
        insert_after(&mut keys, Test, ex);
    }
    if !keys.contains(&Editor) && !files.editor.is_empty() {
        insert_after(&mut keys, ex, Editor);
    }
    if !keys.contains(&Invalidator) && !files.invalidator.is_empty() {
        keys.push(Invalidator);
    }
    keys
}

fn add_files(s: &mut String, files: &ExerciseFiles, kind: ExerciseKind, mode: PrettyMode) {
    open(s, "files", '{', 1);
    for key in files_key_order(files, kind, mode) {
        match key {
            FilesKey::Solution => add_array(s, "solution", &files.solution, 2),
            FilesKey::Test => add_array(s, "test", &files.test, 2),
            FilesKey::Exemplar if kind == ExerciseKind::Concept => {
                add_array(s, "exemplar", &files.example, 2)
            }
            FilesKey::Example if kind == ExerciseKind::Practice => {
                add_array(s, "example", &files.example, 2)
            }
            FilesKey::Editor => add_array(s, "editor", &files.editor, 2),
            FilesKey::Invalidator => add_array(s, "invalidator", &files.invalidator, 2),
            _ => (),
        }
    }
    close(s, "},", 1);
}

fn key_order_for_sync(original: &[ExerciseConfigKey]) -> Vec<ExerciseConfigKey> {
    use ExerciseConfigKey::*;
    if original.is_empty() {
        return vec![Authors, Files, Blurb];
    }
    let mut keys = original.to_vec();
    let find = |keys: &[ExerciseConfigKey], k| keys.iter().position(|&x| x == k);
    if !keys.contains(&Authors) {
        keys.insert(0, Authors);
    }
    if !keys.contains(&Files) {
        let i = find(&keys, Contributors)
            .or(find(&keys, Authors))
            .map_or(0, |i| i + 1);
        keys.insert(i, Files);
    }
    if !keys.contains(&Blurb) {
        let i = [Source, SourceUrl, Custom]
            .iter()
            .find_map(|&k| find(&keys, k))
            .unwrap_or(keys.len());
        keys.insert(i, Blurb);
    }
    keys
}

fn key_order_for_fmt(e: &ExerciseConfig) -> Vec<ExerciseConfigKey> {
    use ExerciseConfigKey::*;
    let non_empty = |v: &Option<Vec<String>>| v.as_ref().is_some_and(|v| !v.is_empty());
    let mut keys = vec![Authors];
    if non_empty(&e.contributors) {
        keys.push(Contributors);
    }
    keys.push(Files);
    if !e.language_versions.is_empty() {
        keys.push(LanguageVersions);
    }
    if e.kind == ExerciseKind::Concept && non_empty(&e.forked_from) {
        keys.push(ForkedFrom);
    }
    // Strip `"test_runner": true`.
    if e.kind == ExerciseKind::Practice && e.test_runner == Some(false) {
        keys.push(TestRunner);
    }
    if e.representer.is_some() {
        keys.push(Representer);
    }
    if !e.icon.is_empty() {
        keys.push(Icon);
    }
    keys.push(Blurb);
    if e.source.is_some() {
        keys.push(Source);
    }
    if e.source_url.is_some() {
        keys.push(SourceUrl);
    }
    if e.custom.as_ref().is_some_and(|c| c.len() > 0) {
        keys.push(Custom);
    }
    keys
}

/// Serializes `e` as pretty-printed JSON, using the original key order (for
/// `PrettyMode::Sync`) or the canonical key order (for `PrettyMode::Fmt`).
///
/// In `PrettyMode::Sync`, any missing required key is added. So to create a
/// blank `.meta/config.json` file, a user can run just
/// `configlet sync -uy --filepaths --metadata -e my-new-exercise`.
pub fn pretty_exercise_config(e: &ExerciseConfig, mode: PrettyMode) -> String {
    use ExerciseConfigKey::*;
    let keys = match mode {
        PrettyMode::Sync => key_order_for_sync(&e.original_key_order),
        PrettyMode::Fmt => key_order_for_fmt(e),
    };
    let is_concept = e.kind == ExerciseKind::Concept;
    let mut s = String::with_capacity(1000);
    s.push('{');
    let array_or_null = |s: &mut String, key, val: &Option<Vec<String>>| match val {
        Some(v) => add_array(s, key, v, 1),
        None => add_null(s, key, 1),
    };
    for key in keys {
        match key {
            Authors => add_array(&mut s, "authors", &e.authors, 1),
            Contributors => array_or_null(&mut s, "contributors", &e.contributors),
            Files => add_files(&mut s, &e.files, e.kind, mode),
            LanguageVersions => add_string(&mut s, "language_versions", &e.language_versions, 1),
            ForkedFrom if is_concept => array_or_null(&mut s, "forked_from", &e.forked_from),
            TestRunner if !is_concept => match e.test_runner {
                Some(b) => add_bool(&mut s, "test_runner", b, 1),
                None => add_null(&mut s, "test_runner", 1),
            },
            Representer => {
                if let Some(r) = e.representer {
                    open(&mut s, "representer", '{', 1);
                    add_int(&mut s, "version", r.version, 2);
                    close(&mut s, "},", 1);
                }
            }
            Icon => add_string(&mut s, "icon", &e.icon, 1),
            Blurb => add_string(&mut s, "blurb", &e.blurb, 1),
            Source => {
                if let Some(v) = &e.source {
                    add_string(&mut s, "source", v, 1);
                }
            }
            SourceUrl => {
                if let Some(v) = &e.source_url {
                    add_string(&mut s, "source_url", v, 1);
                }
            }
            Custom => match &e.custom {
                Some(v) => add_object(&mut s, "custom", v),
                None => add_null(&mut s, "custom", 1),
            },
            ForkedFrom | TestRunner => (),
        }
    }
    remove_comma(&mut s);
    s.push_str("\n}\n");
    s
}

/// Appends a key and its JSON object value, without a trailing comma.
fn add_object(s: &mut String, key: &str, val: &crate::json::Value) {
    if !matches!(val, crate::json::Value::Object(_)) {
        eprintln!("The value of a `{key}` key is not a JSON object:");
        eprintln!("{}", val.pretty());
        std::process::exit(1);
    }
    add_newline_and_indent(s, 1);
    crate::json::escape_into(s, key);
    s.push_str(": ");
    for c in val.pretty().chars() {
        if c == '\n' {
            add_newline_and_indent(s, 1);
        } else {
            s.push(c);
        }
    }
}

/// Returns the exercise config file at `path` in the canonical form.
pub fn format_exercise_config_file(kind: ExerciseKind, path: &str) -> String {
    pretty_exercise_config(&ExerciseConfig::parse_file(kind, path), PrettyMode::Fmt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{Object, Value, parse};
    use crate::types::Representer;
    use ExerciseConfigKey::*;
    use ExerciseKind::*;

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn empty_contents(example_key: &str) -> String {
        format!(
            "{{\n  \"authors\": [],\n  \"files\": {{\n    \"solution\": [],\n    \"test\": [],\n    \"{example_key}\": []\n  }},\n  \"blurb\": \"\"\n}}\n"
        )
    }

    #[test]
    fn empty_exercises() {
        for (kind, key) in [(Concept, "exemplar"), (Practice, "example")] {
            let mut e = ExerciseConfig::new(kind);
            assert_eq!(
                pretty_exercise_config(&e, PrettyMode::Sync),
                empty_contents(key)
            );
            assert_eq!(
                pretty_exercise_config(&e, PrettyMode::Fmt),
                empty_contents(key)
            );
            // `fmt` reorders the mandatory keys.
            e.original_key_order = vec![Blurb, Authors, Files];
            assert_eq!(
                pretty_exercise_config(&e, PrettyMode::Fmt),
                empty_contents(key)
            );
        }
    }

    #[test]
    fn fmt_omits_optional_keys_with_empty_values() {
        for (kind, key) in [(Concept, "exemplar"), (Practice, "example")] {
            let mut e = ExerciseConfig::new(kind);
            e.original_key_order = vec![
                Contributors,
                Files,
                LanguageVersions,
                ForkedFrom,
                Representer,
                Icon,
                Source,
                SourceUrl,
                Custom,
            ];
            e.contributors = Some(vec![]);
            e.files.original_key_order = vec![FilesKey::Editor];
            e.custom = Some(Value::Object(Object::default()));
            assert_eq!(
                pretty_exercise_config(&e, PrettyMode::Fmt),
                empty_contents(key)
            );
        }
    }

    #[test]
    fn sync_keeps_custom_empty_object() {
        let mut e = ExerciseConfig::new(Practice);
        e.original_key_order = vec![Authors, Custom];
        e.authors = strings(&["foo", "bar"]);
        e.custom = Some(Value::Object(Object::default()));
        let expected = "{\n  \"authors\": [\n    \"foo\",\n    \"bar\"\n  ],\n  \"files\": {\n    \"solution\": [],\n    \"test\": [],\n    \"example\": []\n  },\n  \"blurb\": \"\",\n  \"custom\": {}\n}\n";
        assert_eq!(pretty_exercise_config(&e, PrettyMode::Sync), expected);
    }

    #[test]
    fn test_runner_true() {
        let mut e = ExerciseConfig::new(Practice);
        e.original_key_order = vec![TestRunner];
        e.test_runner = Some(true);
        // `fmt` omits `"test_runner": true`, but `sync` keeps it.
        assert_eq!(
            pretty_exercise_config(&e, PrettyMode::Fmt),
            empty_contents("example")
        );
        let expected = "{\n  \"authors\": [],\n  \"files\": {\n    \"solution\": [],\n    \"test\": [],\n    \"example\": []\n  },\n  \"test_runner\": true,\n  \"blurb\": \"\"\n}\n";
        assert_eq!(pretty_exercise_config(&e, PrettyMode::Sync), expected);
    }

    #[test]
    fn sync_writes_null() {
        let mut e = ExerciseConfig::new(Practice);
        e.original_key_order = vec![Contributors];
        let expected = "{\n  \"authors\": [],\n  \"contributors\": null,\n  \"files\": {\n    \"solution\": [],\n    \"test\": [],\n    \"example\": []\n  },\n  \"blurb\": \"\"\n}\n";
        assert_eq!(pretty_exercise_config(&e, PrettyMode::Sync), expected);
    }

    fn populated(kind: ExerciseKind) -> ExerciseConfig {
        let custom = r#"{"foo": true, "bar": 7, "baz": "hi", "stuff": [1, 2, 3], "my_object": {"foo": false, "bar": ["a", "b", "c"]}}"#;
        let mut e = ExerciseConfig::new(kind);
        e.original_key_order = vec![
            Authors,
            Contributors,
            Files,
            LanguageVersions,
            ForkedFrom,
            TestRunner,
            Icon,
            Representer,
            Blurb,
            Source,
            SourceUrl,
            Custom,
        ];
        e.authors = strings(&["author1"]);
        e.contributors = Some(strings(&["contributor1"]));
        e.files = ExerciseFiles {
            original_key_order: vec![
                FilesKey::Solution,
                FilesKey::Test,
                FilesKey::Exemplar,
                FilesKey::Example,
                FilesKey::Editor,
            ],
            solution: strings(&["lasagna.foo"]),
            test: strings(&["test_lasagna.foo"]),
            example: strings(&[".meta/example.foo"]),
            editor: strings(&["extra_file.foo"]),
            invalidator: vec![],
        };
        e.language_versions = ">=1.2.3".into();
        if kind == Concept {
            e.forked_from = Some(strings(&["bar/lovely-lasagna"]));
        } else {
            e.test_runner = Some(false);
        }
        e.icon = "myicon".into();
        e.representer = Some(Representer { version: 42 });
        e.blurb = "Learn about the basics of Foo.".into();
        e.source = Some("mysource".into());
        e.source_url = Some("https://example.com".into());
        e.custom = Some(parse(custom, "").unwrap());
        e
    }

    fn populated_contents(kind: ExerciseKind, icon_before_representer: bool) -> String {
        let (example_key, unique) = match kind {
            Concept => (
                "exemplar",
                "  \"forked_from\": [\n    \"bar/lovely-lasagna\"\n  ],\n",
            ),
            Practice => ("example", "  \"test_runner\": false,\n"),
        };
        let icon = "  \"icon\": \"myicon\",\n";
        let representer = "  \"representer\": {\n    \"version\": 42\n  },\n";
        let middle = if icon_before_representer {
            format!("{icon}{representer}")
        } else {
            format!("{representer}{icon}")
        };
        format!(
            "{{\n  \"authors\": [\n    \"author1\"\n  ],\n  \"contributors\": [\n    \"contributor1\"\n  ],\n  \"files\": {{\n    \"solution\": [\n      \"lasagna.foo\"\n    ],\n    \"test\": [\n      \"test_lasagna.foo\"\n    ],\n    \"{example_key}\": [\n      \".meta/example.foo\"\n    ],\n    \"editor\": [\n      \"extra_file.foo\"\n    ]\n  }},\n  \"language_versions\": \">=1.2.3\",\n{unique}{middle}  \"blurb\": \"Learn about the basics of Foo.\",\n  \"source\": \"mysource\",\n  \"source_url\": \"https://example.com\",\n  \"custom\": {{\n    \"foo\": true,\n    \"bar\": 7,\n    \"baz\": \"hi\",\n    \"stuff\": [\n      1,\n      2,\n      3\n    ],\n    \"my_object\": {{\n      \"foo\": false,\n      \"bar\": [\n        \"a\",\n        \"b\",\n        \"c\"\n      ]\n    }}\n  }}\n}}\n"
        )
    }

    #[test]
    fn populated_exercises() {
        for kind in [Concept, Practice] {
            let mut e = populated(kind);
            assert_eq!(
                pretty_exercise_config(&e, PrettyMode::Sync),
                populated_contents(kind, true)
            );
            // `fmt` uses the canonical key order, whatever the original order.
            for i in 0..e.original_key_order.len() {
                e.original_key_order.rotate_left(i);
                e.files.original_key_order.reverse();
                assert_eq!(
                    pretty_exercise_config(&e, PrettyMode::Fmt),
                    populated_contents(kind, false)
                );
            }
        }
    }

    /// Serializes `e` in the canonical form via `json::Value`: all fields in
    /// the canonical order, removing those with empty values.
    fn fmt_via_value(e: &ExerciseConfig) -> String {
        let s = |v: &str| Value::String(v.into());
        let a = |v: &[String]| Value::Array(v.iter().map(|x| s(x)).collect());
        let mut o = Object::default();
        o.insert("authors".into(), a(&e.authors));
        if let Some(c) = e.contributors.as_ref().filter(|c| !c.is_empty()) {
            o.insert("contributors".into(), a(c));
        }
        let mut files = Object::default();
        files.insert("solution".into(), a(&e.files.solution));
        files.insert("test".into(), a(&e.files.test));
        files.insert(
            (if e.kind == Concept {
                "exemplar"
            } else {
                "example"
            })
            .into(),
            a(&e.files.example),
        );
        for (k, v) in [
            ("editor", &e.files.editor),
            ("invalidator", &e.files.invalidator),
        ] {
            if !v.is_empty() {
                files.insert(k.into(), a(v));
            }
        }
        o.insert("files".into(), Value::Object(files));
        if !e.language_versions.is_empty() {
            o.insert("language_versions".into(), s(&e.language_versions));
        }
        if let Some(f) = e.forked_from.as_ref().filter(|f| !f.is_empty()) {
            o.insert("forked_from".into(), a(f));
        }
        if e.test_runner == Some(false) {
            o.insert("test_runner".into(), Value::Bool(false));
        }
        if let Some(r) = e.representer {
            o.insert(
                "representer".into(),
                parse(&format!("{{\"version\": {}}}", r.version), "").unwrap(),
            );
        }
        if !e.icon.is_empty() {
            o.insert("icon".into(), s(&e.icon));
        }
        o.insert("blurb".into(), s(&e.blurb));
        for (k, v) in [("source", &e.source), ("source_url", &e.source_url)] {
            if let Some(v) = v {
                o.insert(k.into(), s(v));
            }
        }
        if let Some(c) = e.custom.as_ref().filter(|c| c.len() > 0) {
            o.insert("custom".into(), c.clone());
        }
        Value::Object(o).pretty() + "\n"
    }

    #[test]
    fn every_elixir_exercise() {
        // `sync` keeps every value and the key order (except `title`, which configlet doesn't use).
        let (dir, _guard) = crate::test_support::elixir("8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993");
        for (kind, name) in [(Concept, "concept"), (Practice, "practice")] {
            let exercises_dir = format!("{dir}/exercises/{name}");
            for slug in crate::fs::sorted_subdirs(&exercises_dir) {
                let path = format!("{exercises_dir}/{slug}/.meta/config.json");
                let e = ExerciseConfig::parse_file(kind, &path);
                let Value::Object(mut o) =
                    parse(&std::fs::read_to_string(&path).unwrap(), "").unwrap()
                else {
                    panic!("{path} is not an object");
                };
                o.0.retain(|(k, _)| k != "title");
                assert_eq!(
                    pretty_exercise_config(&e, PrettyMode::Sync),
                    Value::Object(o).pretty() + "\n",
                    "{path}"
                );
                assert_eq!(
                    pretty_exercise_config(&e, PrettyMode::Fmt),
                    fmt_via_value(&e),
                    "{path}"
                );
            }
        }
    }

    #[test]
    fn parse_file_records_key_order() {
        let (dir, _guard) = crate::test_support::elixir("8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993");
        let lasagna = ExerciseConfig::parse_file(
            Concept,
            &format!("{dir}/exercises/concept/lasagna/.meta/config.json"),
        );
        let mut expected = ExerciseConfig::new(Concept);
        expected.original_key_order = vec![
            Blurb,
            Authors,
            Contributors,
            Files,
            ForkedFrom,
            LanguageVersions,
        ];
        expected.authors = strings(&["neenjaw"]);
        expected.contributors = Some(strings(&["angelikatyborska"]));
        expected.files.original_key_order =
            vec![FilesKey::Solution, FilesKey::Test, FilesKey::Exemplar];
        expected.files.solution = strings(&["lib/lasagna.ex"]);
        expected.files.test = strings(&["test/lasagna_test.exs"]);
        expected.files.example = strings(&[".meta/exemplar.ex"]);
        expected.language_versions = ">=1.10".into();
        expected.forked_from = Some(strings(&["csharp/lucians-luscious-lasagna"]));
        expected.blurb = "Learn about the basics of Elixir by following a lasagna recipe.".into();
        assert_eq!(lasagna, expected);

        let darts = ExerciseConfig::parse_file(
            Practice,
            &format!("{dir}/exercises/practice/darts/.meta/config.json"),
        );
        let mut expected = ExerciseConfig::new(Practice);
        expected.original_key_order = vec![Authors, Contributors, Files, Blurb, Source];
        expected.authors = strings(&["jiegillet"]);
        expected.contributors = Some(strings(&["angelikatyborska"]));
        expected.files.original_key_order =
            vec![FilesKey::Example, FilesKey::Solution, FilesKey::Test];
        expected.files.solution = strings(&["lib/darts.ex"]);
        expected.files.test = strings(&["test/darts_test.exs"]);
        expected.files.example = strings(&[".meta/example.ex"]);
        expected.blurb =
            "Write a function that returns the earned points in a single toss of a Darts game."
                .into();
        expected.source = Some(
            "Inspired by an exercise created by a professor Della Paolera in Argentina".into(),
        );
        assert_eq!(darts, expected);
    }
}
