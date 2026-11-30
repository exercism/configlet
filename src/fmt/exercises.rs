//! Writing an exercise `.meta/config.json` file.

use crate::types::{ExerciseConfig, ExerciseKind};

/// Returns the exercise config file at `path` in the canonical form.
pub fn format_exercise_config_file(kind: ExerciseKind, path: &str) -> String {
    ExerciseConfig::parse_file(kind, path).to_pretty_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        ConceptExerciseConfig, ConceptExerciseFiles, PracticeExerciseConfig, PracticeExerciseFiles,
        Representer,
    };
    use ExerciseKind::*;
    use serde_json::{Map, json};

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
        let concept = ExerciseConfig::Concept(ConceptExerciseConfig {
            contributors: Some(vec![]),
            forked_from: Some(vec![]),
            custom: Some(Map::new()),
            ..Default::default()
        });
        assert_eq!(concept.to_pretty_json(), empty_contents("exemplar"));

        let practice = ExerciseConfig::Practice(PracticeExerciseConfig {
            contributors: Some(vec![]),
            custom: Some(Map::new()),
            ..Default::default()
        });
        assert_eq!(practice.to_pretty_json(), empty_contents("example"));
    }

    #[test]
    fn omits_test_runner_true() {
        let e = ExerciseConfig::Practice(PracticeExerciseConfig {
            test_runner: Some(true),
            ..Default::default()
        });
        assert_eq!(e.to_pretty_json(), empty_contents("example"));
    }

    fn populated(kind: ExerciseKind) -> ExerciseConfig {
        let custom = r#"{"foo": true, "bar": 7, "baz": "hi", "stuff": [1, 2, 3], "my_object": {"foo": false, "bar": ["a", "b", "c"]}}"#;
        let p = PracticeExerciseConfig {
            authors: strings(&["author1"]),
            contributors: Some(strings(&["contributor1"])),
            files: PracticeExerciseFiles {
                solution: strings(&["lasagna.foo"]),
                test: strings(&["test_lasagna.foo"]),
                example: strings(&[".meta/example.foo"]),
                editor: strings(&["extra_file.foo"]),
                invalidator: vec![],
            },
            language_versions: ">=1.2.3".into(),
            test_runner: Some(false),
            representer: Some(Representer { version: 42 }),
            icon: "myicon".into(),
            blurb: "Learn about the basics of Foo.".into(),
            source: Some("mysource".into()),
            source_url: Some("https://example.com".into()),
            custom: Some(serde_json::from_str(custom).unwrap()),
        };
        match kind {
            Practice => ExerciseConfig::Practice(p),
            Concept => ExerciseConfig::Concept(ConceptExerciseConfig {
                authors: p.authors,
                contributors: p.contributors,
                files: ConceptExerciseFiles {
                    solution: p.files.solution,
                    test: p.files.test,
                    exemplar: p.files.example,
                    editor: p.files.editor,
                    invalidator: p.files.invalidator,
                },
                language_versions: p.language_versions,
                forked_from: Some(strings(&["bar/lovely-lasagna"])),
                representer: p.representer,
                icon: p.icon,
                blurb: p.blurb,
                source: p.source,
                source_url: p.source_url,
                custom: p.custom,
            }),
        }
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

    /// Builds the canonical form of an exercise config `$e` by hand: all
    /// fields in the canonical order, removing those with empty values.
    /// `$example` names the `exemplar` or `example` files field, and
    /// `$unique` gives the `forked_from` or `test_runner` key and value.
    macro_rules! canonical {
        ($e:ident, $example:ident, $unique:expr) => {{
            let mut o = Map::new();
            o.insert("authors".into(), json!($e.authors));
            if let Some(c) = $e.contributors.as_ref().filter(|c| !c.is_empty()) {
                o.insert("contributors".into(), json!(c));
            }
            let mut files = Map::new();
            files.insert("solution".into(), json!($e.files.solution));
            files.insert("test".into(), json!($e.files.test));
            files.insert(stringify!($example).into(), json!($e.files.$example));
            for (k, v) in [
                ("editor", &$e.files.editor),
                ("invalidator", &$e.files.invalidator),
            ] {
                if !v.is_empty() {
                    files.insert(k.into(), json!(v));
                }
            }
            o.insert("files".into(), files.into());
            if !$e.language_versions.is_empty() {
                o.insert("language_versions".into(), json!($e.language_versions));
            }
            if let Some((k, v)) = $unique {
                o.insert(String::from(k), v);
            }
            if let Some(r) = $e.representer {
                o.insert("representer".into(), json!({ "version": r.version }));
            }
            if !$e.icon.is_empty() {
                o.insert("icon".into(), json!($e.icon));
            }
            o.insert("blurb".into(), json!($e.blurb));
            for (k, v) in [("source", &$e.source), ("source_url", &$e.source_url)] {
                if let Some(v) = v {
                    o.insert(k.into(), json!(v));
                }
            }
            if let Some(c) = $e.custom.as_ref().filter(|c| !c.is_empty()) {
                o.insert("custom".into(), json!(c));
            }
            serde_json::to_string_pretty(&o).unwrap() + "\n"
        }};
    }

    fn canonical(e: &ExerciseConfig) -> String {
        match e {
            ExerciseConfig::Concept(c) => canonical!(
                c,
                exemplar,
                c.forked_from
                    .as_ref()
                    .filter(|f| !f.is_empty())
                    .map(|f| ("forked_from", json!(f)))
            ),
            ExerciseConfig::Practice(p) => canonical!(
                p,
                example,
                (p.test_runner == Some(false)).then(|| ("test_runner", json!(false)))
            ),
        }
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
        let expected = ExerciseConfig::Concept(ConceptExerciseConfig {
            authors: strings(&["neenjaw"]),
            contributors: Some(strings(&["angelikatyborska"])),
            files: ConceptExerciseFiles {
                solution: strings(&["lib/lasagna.ex"]),
                test: strings(&["test/lasagna_test.exs"]),
                exemplar: strings(&[".meta/exemplar.ex"]),
                ..Default::default()
            },
            language_versions: ">=1.10".into(),
            forked_from: Some(strings(&["csharp/lucians-luscious-lasagna"])),
            blurb: "Learn about the basics of Elixir by following a lasagna recipe.".into(),
            ..Default::default()
        });
        assert_eq!(lasagna, expected);

        let darts = ExerciseConfig::parse_file(
            Practice,
            &format!("{dir}/exercises/practice/darts/.meta/config.json"),
        );
        let expected = ExerciseConfig::Practice(PracticeExerciseConfig {
            authors: strings(&["jiegillet"]),
            contributors: Some(strings(&["angelikatyborska"])),
            files: PracticeExerciseFiles {
                solution: strings(&["lib/darts.ex"]),
                test: strings(&["test/darts_test.exs"]),
                example: strings(&[".meta/example.ex"]),
                ..Default::default()
            },
            blurb:
                "Write a function that returns the earned points in a single toss of a Darts game."
                    .into(),
            source: Some(
                "Inspired by an exercise created by a professor Della Paolera in Argentina".into(),
            ),
            ..Default::default()
        });
        assert_eq!(darts, expected);
    }
}
