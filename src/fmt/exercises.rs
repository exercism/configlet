//! Writing an exercise `.meta/config.json` file.

use crate::types::{ExerciseConfig, ExerciseKind};

/// Returns the exercise config file at `path` in the canonical form.
pub fn format_exercise_config_file(kind: ExerciseKind, path: &str) -> String {
    ExerciseConfig::parse_file(kind, path).to_pretty_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{ExerciseFiles, Representer};
    use ExerciseKind::*;
    use serde_json::{Map, Value, json};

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
            assert_eq!(
                ExerciseConfig::new(kind).to_pretty_json(),
                empty_contents(key)
            );
        }
    }

    #[test]
    fn omits_optional_keys_with_empty_values() {
        for (kind, key) in [(Concept, "exemplar"), (Practice, "example")] {
            let mut e = ExerciseConfig::new(kind);
            e.contributors = Some(vec![]);
            e.forked_from = Some(vec![]);
            e.custom = Some(Map::new());
            assert_eq!(e.to_pretty_json(), empty_contents(key));
        }
    }

    #[test]
    fn omits_test_runner_true() {
        let mut e = ExerciseConfig::new(Practice);
        e.test_runner = Some(true);
        assert_eq!(e.to_pretty_json(), empty_contents("example"));
    }

    fn populated(kind: ExerciseKind) -> ExerciseConfig {
        let custom = r#"{"foo": true, "bar": 7, "baz": "hi", "stuff": [1, 2, 3], "my_object": {"foo": false, "bar": ["a", "b", "c"]}}"#;
        let mut e = ExerciseConfig::new(kind);
        e.authors = strings(&["author1"]);
        e.contributors = Some(strings(&["contributor1"]));
        let example = Some(strings(&[".meta/example.foo"]));
        e.files = ExerciseFiles {
            solution: strings(&["lasagna.foo"]),
            test: strings(&["test_lasagna.foo"]),
            exemplar: example.clone().filter(|_| kind == Concept),
            example: example.filter(|_| kind == Practice),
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
        e.custom = Some(serde_json::from_str(custom).unwrap());
        e
    }

    fn populated_contents(kind: ExerciseKind) -> String {
        let (example_key, unique) = match kind {
            Concept => (
                "exemplar",
                "  \"forked_from\": [\n    \"bar/lovely-lasagna\"\n  ],\n",
            ),
            Practice => ("example", "  \"test_runner\": false,\n"),
        };
        format!(
            "{{\n  \"authors\": [\n    \"author1\"\n  ],\n  \"contributors\": [\n    \"contributor1\"\n  ],\n  \"files\": {{\n    \"solution\": [\n      \"lasagna.foo\"\n    ],\n    \"test\": [\n      \"test_lasagna.foo\"\n    ],\n    \"{example_key}\": [\n      \".meta/example.foo\"\n    ],\n    \"editor\": [\n      \"extra_file.foo\"\n    ]\n  }},\n  \"language_versions\": \">=1.2.3\",\n{unique}  \"representer\": {{\n    \"version\": 42\n  }},\n  \"icon\": \"myicon\",\n  \"blurb\": \"Learn about the basics of Foo.\",\n  \"source\": \"mysource\",\n  \"source_url\": \"https://example.com\",\n  \"custom\": {{\n    \"foo\": true,\n    \"bar\": 7,\n    \"baz\": \"hi\",\n    \"stuff\": [\n      1,\n      2,\n      3\n    ],\n    \"my_object\": {{\n      \"foo\": false,\n      \"bar\": [\n        \"a\",\n        \"b\",\n        \"c\"\n      ]\n    }}\n  }}\n}}\n"
        )
    }

    #[test]
    fn populated_exercises() {
        for kind in [Concept, Practice] {
            assert_eq!(populated(kind).to_pretty_json(), populated_contents(kind));
        }
    }

    /// Builds the canonical form of `e` by hand: all fields in the canonical
    /// order, removing those with empty values.
    fn canonical(e: &ExerciseConfig) -> String {
        let mut o = Map::new();
        o.insert("authors".into(), json!(e.authors));
        if let Some(c) = e.contributors.as_ref().filter(|c| !c.is_empty()) {
            o.insert("contributors".into(), json!(c));
        }
        let mut files = Map::new();
        files.insert("solution".into(), json!(e.files.solution));
        files.insert("test".into(), json!(e.files.test));
        for (k, v) in [
            ("exemplar", &e.files.exemplar),
            ("example", &e.files.example),
        ] {
            if let Some(v) = v {
                files.insert(k.into(), json!(v));
            }
        }
        for (k, v) in [
            ("editor", &e.files.editor),
            ("invalidator", &e.files.invalidator),
        ] {
            if !v.is_empty() {
                files.insert(k.into(), json!(v));
            }
        }
        o.insert("files".into(), Value::Object(files));
        if !e.language_versions.is_empty() {
            o.insert("language_versions".into(), json!(e.language_versions));
        }
        if let Some(f) = e.forked_from.as_ref().filter(|f| !f.is_empty()) {
            o.insert("forked_from".into(), json!(f));
        }
        if e.test_runner == Some(false) {
            o.insert("test_runner".into(), json!(false));
        }
        if let Some(r) = e.representer {
            o.insert("representer".into(), json!({ "version": r.version }));
        }
        if !e.icon.is_empty() {
            o.insert("icon".into(), json!(e.icon));
        }
        o.insert("blurb".into(), json!(e.blurb));
        for (k, v) in [("source", &e.source), ("source_url", &e.source_url)] {
            if let Some(v) = v {
                o.insert(k.into(), json!(v));
            }
        }
        if let Some(c) = e.custom.as_ref().filter(|c| !c.is_empty()) {
            o.insert("custom".into(), json!(c));
        }
        serde_json::to_string_pretty(&o).unwrap() + "\n"
    }

    #[test]
    fn every_elixir_exercise() {
        let (dir, _guard) = crate::test_support::elixir("8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993");
        for (kind, name) in [(Concept, "concept"), (Practice, "practice")] {
            let exercises_dir = format!("{dir}/exercises/{name}");
            for slug in crate::fs::sorted_subdirs(&exercises_dir) {
                let path = format!("{exercises_dir}/{slug}/.meta/config.json");
                let e = ExerciseConfig::parse_file(kind, &path);
                assert_eq!(e.to_pretty_json(), canonical(&e), "{path}");
            }
        }
    }

    #[test]
    fn parse_file() {
        let (dir, _guard) = crate::test_support::elixir("8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993");
        let lasagna = ExerciseConfig::parse_file(
            Concept,
            &format!("{dir}/exercises/concept/lasagna/.meta/config.json"),
        );
        let mut expected = ExerciseConfig::new(Concept);
        expected.authors = strings(&["neenjaw"]);
        expected.contributors = Some(strings(&["angelikatyborska"]));
        expected.files.solution = strings(&["lib/lasagna.ex"]);
        expected.files.test = strings(&["test/lasagna_test.exs"]);
        expected.files.exemplar = Some(strings(&[".meta/exemplar.ex"]));
        expected.language_versions = ">=1.10".into();
        expected.forked_from = Some(strings(&["csharp/lucians-luscious-lasagna"]));
        expected.blurb = "Learn about the basics of Elixir by following a lasagna recipe.".into();
        assert_eq!(lasagna, expected);

        let darts = ExerciseConfig::parse_file(
            Practice,
            &format!("{dir}/exercises/practice/darts/.meta/config.json"),
        );
        let mut expected = ExerciseConfig::new(Practice);
        expected.authors = strings(&["jiegillet"]);
        expected.contributors = Some(strings(&["angelikatyborska"]));
        expected.files.solution = strings(&["lib/darts.ex"]);
        expected.files.test = strings(&["test/darts_test.exs"]);
        expected.files.example = Some(strings(&[".meta/example.ex"]));
        expected.blurb =
            "Write a function that returns the earned points in a single toss of a Darts game."
                .into();
        expected.source = Some(
            "Inspired by an exercise created by a professor Della Paolera in Argentina".into(),
        );
        assert_eq!(darts, expected);
    }
}
