//! The strongly typed track, exercise, approaches and articles config files.
//!
//! Fields are declared in the canonical order, so that `fmt` can serialize
//! these structs directly.

use crate::error::{Error, Result};
use crate::lint::checks::is_kebab_case;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Missing,
    Wip,
    Beta,
    Active,
    Deprecated,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Missing => "missing",
            Status::Wip => "wip",
            Status::Beta => "beta",
            Status::Active => "active",
            Status::Deprecated => "deprecated",
        }
    }

    /// Returns true if an exercise with this status appears on the website.
    pub fn is_visible(self) -> bool {
        matches!(self, Status::Missing | Status::Beta | Status::Active)
    }

    fn is_missing(&self) -> bool {
        *self == Status::Missing
    }
}

fn is_none_or_empty<T>(v: &Option<Vec<T>>) -> bool {
    v.as_ref().is_none_or(Vec::is_empty)
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ConceptExercise {
    pub slug: String,
    pub name: String,
    pub uuid: String,
    pub concepts: Vec<String>,
    pub prerequisites: Vec<String>,
    #[serde(skip_serializing_if = "Status::is_missing")]
    pub status: Status,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PracticeExercise {
    pub slug: String,
    pub name: String,
    #[serde(
        alias = "problemSpecificationsSlug",
        skip_serializing_if = "Option::is_none"
    )]
    pub problem_specifications_slug: Option<String>,
    pub uuid: String,
    pub practices: Vec<String>,
    pub prerequisites: Vec<String>,
    pub difficulty: i64,
    #[serde(skip_serializing_if = "Status::is_missing")]
    pub status: Status,
    #[serde(skip_serializing_if = "is_none_or_empty")]
    pub topics: Option<Vec<String>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Exercises {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub concept: Vec<ConceptExercise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub practice: Vec<PracticeExercise>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub foregone: Vec<String>,
}

/// The slugs of the exercises to operate on, in alphabetical order.
pub struct ExerciseSlugs {
    pub concept: Vec<String>,
    /// The Practice Exercises that are not deprecated.
    pub practice: Vec<String>,
}

impl ExerciseSlugs {
    /// Returns each slug with its kind: first the Concept Exercises, then
    /// the Practice Exercises.
    pub fn iter(&self) -> impl Iterator<Item = (ExerciseKind, &str)> {
        let concept = self
            .concept
            .iter()
            .map(|s| (ExerciseKind::Concept, s.as_str()));
        let practice = self
            .practice
            .iter()
            .map(|s| (ExerciseKind::Practice, s.as_str()));
        concept.chain(practice)
    }
}

impl Exercises {
    /// Returns the exercise slugs on the track. If `only` is not empty,
    /// returns only that slug, or an error if that exercise is not on the
    /// track.
    pub fn slugs(&self, only: &str, track_config_path: &Path) -> Result<ExerciseSlugs> {
        let mut concept: Vec<String> = self.concept.iter().map(|e| e.slug.clone()).collect();
        let mut practice: Vec<String> = self
            .practice
            .iter()
            .filter(|e| e.status != Status::Deprecated)
            .map(|e| e.slug.clone())
            .collect();
        concept.sort();
        practice.sort();
        if only.is_empty() {
            return Ok(ExerciseSlugs { concept, practice });
        }
        let only = vec![only.to_string()];
        if concept.contains(&only[0]) {
            Ok(ExerciseSlugs {
                concept: only,
                practice: vec![],
            })
        } else if practice.contains(&only[0]) {
            Ok(ExerciseSlugs {
                concept: vec![],
                practice: only,
            })
        } else {
            Err(Error::Message(format!(
                "The `-e, --exercise` option was used to specify an exercise slug, but `{}` \
                 is not an slug in the track config:\n{}",
                only[0],
                track_config_path.display()
            )))
        }
    }

    fn is_empty(&self) -> bool {
        self.concept.is_empty() && self.practice.is_empty() && self.foregone.is_empty()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FilePatterns {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub solution: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub test: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub example: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exemplar: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub editor: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalidator: Vec<String>,
}

impl FilePatterns {
    fn is_empty(&self) -> bool {
        [
            &self.solution,
            &self.test,
            &self.example,
            &self.exemplar,
            &self.editor,
            &self.invalidator,
        ]
        .iter()
        .all(|v| v.is_empty())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IndentStyle {
    #[default]
    Space,
    Tab,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OnlineEditor {
    #[serde(alias = "indentStyle")]
    pub indent_style: IndentStyle,
    #[serde(alias = "indentSize")]
    pub indent_size: i64,
    #[serde(
        alias = "highlightjsLanguage",
        skip_serializing_if = "String::is_empty"
    )]
    pub highlightjs_language: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Tags {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub all: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub any: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not: Vec<String>,
}

impl Tags {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.any.is_empty() && self.not.is_empty()
    }
}

fn is_none_or_empty_tags(tags: &Option<Tags>) -> bool {
    tags.as_ref().is_none_or(Tags::is_empty)
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Concept {
    pub uuid: String,
    pub slug: String,
    pub name: String,
    #[serde(skip_serializing_if = "is_none_or_empty_tags")]
    pub tags: Option<Tags>,
    #[serde(skip_serializing_if = "Status::is_missing")]
    pub status: Status,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct KeyFeature {
    pub title: String,
    pub content: String,
    pub icon: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TestRunner {
    #[serde(alias = "averageRunTime")]
    pub average_run_time: i64,
}

impl TestRunner {
    fn is_unset(&self) -> bool {
        self.average_run_time <= 0
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TrackStatus {
    #[serde(alias = "conceptExercises")]
    pub concept_exercises: bool,
    #[serde(alias = "testRunner")]
    pub test_runner: bool,
    pub representer: bool,
    pub analyzer: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct TrackConfig {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub slug: String,
    pub active: bool,
    pub status: TrackStatus,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub blurb: String,
    pub version: i64,
    #[serde(alias = "onlineEditor")]
    pub online_editor: OnlineEditor,
    #[serde(alias = "testRunner", skip_serializing_if = "TestRunner::is_unset")]
    pub test_runner: TestRunner,
    #[serde(skip_serializing_if = "FilePatterns::is_empty")]
    pub files: FilePatterns,
    #[serde(skip_serializing_if = "Exercises::is_empty")]
    pub exercises: Exercises,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub concepts: Vec<Concept>,
    #[serde(alias = "keyFeatures", skip_serializing_if = "Vec::is_empty")]
    pub key_features: Vec<KeyFeature>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl TrackConfig {
    /// Returns the config in the canonical form, with the tags sorted.
    pub fn to_pretty_json(&self) -> String {
        let mut t = self.clone();
        t.tags.sort();
        to_pretty_json(&t)
    }

    /// Parses the contents of a track `config.json` file. A failure here
    /// indicates a bug, because `configlet lint` checks the file first.
    pub fn from_contents(contents: &str) -> Result<TrackConfig> {
        let config: TrackConfig = serde_json::from_str(contents).map_err(|e| {
            Error::Usage(format!(
                "JSON parsing error:\nconfig.json: {e}\n\n{BUG_NOTICE}"
            ))
        })?;
        config.check_slugs()
    }

    /// Parses the track `config.json` file at `path`. An empty file gives
    /// the default config.
    pub fn read(path: &Path) -> Result<TrackConfig> {
        parse_file::<TrackConfig>(path)?.check_slugs()
    }

    /// Returns the config if every exercise slug is kebab-case.
    fn check_slugs(self) -> Result<TrackConfig> {
        let e = &self.exercises;
        let slugs = e.concept.iter().map(|e| &e.slug);
        match slugs
            .chain(e.practice.iter().map(|e| &e.slug))
            .find(|s| !is_kebab_case(s))
        {
            Some(slug) => Err(Error::Message(format!(
                "Error: the track `config.json` file contains an exercise slug of \"{slug}\", \
                 which is not a kebab-case string"
            ))),
            None => Ok(self),
        }
    }
}

const BUG_NOTICE: &str = "\
--------------------------------------------------------------------------------
THIS IS A CONFIGLET BUG. PLEASE REPORT IT.

The JSON parsing error above should not occur - it indicates a bug in configlet!

If you are seeing this, please open an issue in this repo:
https://github.com/exercism/configlet

Please include:
- a copy of the error message above
- the contents of the track `config.json` file at the time `configlet lint` ran

Thank you.
--------------------------------------------------------------------------------
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseKind {
    Concept,
    Practice,
}

impl ExerciseKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ExerciseKind::Concept => "concept",
            ExerciseKind::Practice => "practice",
        }
    }
}

/// The `files` of a Concept Exercise `.meta/config.json` file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ConceptExerciseFiles {
    pub solution: Vec<String>,
    pub test: Vec<String>,
    pub exemplar: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub editor: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalidator: Vec<String>,
}

/// The `files` of a Practice Exercise `.meta/config.json` file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PracticeExerciseFiles {
    pub solution: Vec<String>,
    pub test: Vec<String>,
    pub example: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub editor: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub invalidator: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Representer {
    pub version: i64,
}

fn is_none_or_true(v: &Option<bool>) -> bool {
    *v != Some(false)
}

fn is_none_or_empty_map(v: &Option<Map<String, Value>>) -> bool {
    v.as_ref().is_none_or(Map::is_empty)
}

/// A Concept Exercise `.meta/config.json` file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ConceptExerciseConfig {
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "is_none_or_empty")]
    pub contributors: Option<Vec<String>>,
    pub files: ConceptExerciseFiles,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language_versions: String,
    #[serde(skip_serializing_if = "is_none_or_empty")]
    pub forked_from: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub representer: Option<Representer>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub blurb: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(skip_serializing_if = "is_none_or_empty_map")]
    pub custom: Option<Map<String, Value>>,
}

/// A Practice Exercise `.meta/config.json` file.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PracticeExerciseConfig {
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "is_none_or_empty")]
    pub contributors: Option<Vec<String>>,
    pub files: PracticeExerciseFiles,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub language_versions: String,
    #[serde(skip_serializing_if = "is_none_or_true")]
    pub test_runner: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub representer: Option<Representer>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    pub blurb: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    #[serde(skip_serializing_if = "is_none_or_empty_map")]
    pub custom: Option<Map<String, Value>>,
}

/// An exercise `.meta/config.json` file. The file has no key that says which
/// kind of exercise it belongs to, so the caller passes the kind in.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum ExerciseConfig {
    Concept(ConceptExerciseConfig),
    Practice(PracticeExerciseConfig),
}

impl ExerciseConfig {
    pub fn new(kind: ExerciseKind) -> Self {
        match kind {
            ExerciseKind::Concept => ExerciseConfig::Concept(Default::default()),
            ExerciseKind::Practice => ExerciseConfig::Practice(Default::default()),
        }
    }

    /// Parses the exercise config file at `path`.
    pub fn parse_file(kind: ExerciseKind, path: &Path) -> Result<Self> {
        Ok(match kind {
            ExerciseKind::Concept => ExerciseConfig::Concept(parse_file(path)?),
            ExerciseKind::Practice => ExerciseConfig::Practice(parse_file(path)?),
        })
    }

    pub fn authors_mut(&mut self) -> &mut Vec<String> {
        match self {
            ExerciseConfig::Concept(c) => &mut c.authors,
            ExerciseConfig::Practice(p) => &mut p.authors,
        }
    }

    pub fn to_pretty_json(&self) -> String {
        to_pretty_json(self)
    }
}

/// The approaches or the articles of an exercise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocumentKind {
    Approaches,
    Articles,
}

impl DocumentKind {
    /// The name of one document of this kind.
    pub fn name(self) -> &'static str {
        match self {
            DocumentKind::Approaches => "approach",
            DocumentKind::Articles => "article",
        }
    }

    /// The key of the array of documents in the `config.json` file.
    pub fn key(self) -> &'static str {
        match self {
            DocumentKind::Approaches => "approaches",
            DocumentKind::Articles => "articles",
        }
    }

    /// The directory of the documents, in the exercise directory.
    pub fn dir(self) -> &'static str {
        match self {
            DocumentKind::Approaches => ".approaches",
            DocumentKind::Articles => ".articles",
        }
    }

    pub fn snippet(self) -> &'static str {
        match self {
            DocumentKind::Approaches => "snippet.txt",
            DocumentKind::Articles => "snippet.md",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ApproachesIntroduction {
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contributors: Vec<String>,
}

impl ApproachesIntroduction {
    fn is_unset(&self) -> bool {
        self.authors.is_empty()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Approach {
    pub uuid: String,
    pub slug: String,
    pub title: String,
    pub blurb: String,
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contributors: Vec<String>,
    #[serde(skip_serializing_if = "is_none_or_empty_tags")]
    pub tags: Option<Tags>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ApproachesConfig {
    #[serde(skip_serializing_if = "ApproachesIntroduction::is_unset")]
    pub introduction: ApproachesIntroduction,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub approaches: Vec<Approach>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Article {
    pub uuid: String,
    pub slug: String,
    pub title: String,
    pub blurb: String,
    pub authors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contributors: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ArticlesConfig {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub articles: Vec<Article>,
}

/// Returns `value` as pretty-printed JSON, with a final newline. Optional
/// keys with empty values are left out.
pub fn to_pretty_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string_pretty(value).unwrap() + "\n"
}

/// Parses the JSON file at `path` as a `T`. Returns the default `T` if the
/// file is empty.
pub fn parse_file<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    let path_str = path.display();
    let contents = std::fs::read(path)
        .map_err(|_| Error::Message(format!("Error: cannot open: {path_str}")))?;
    if contents.is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(&String::from_utf8_lossy(&contents))
        .map_err(|e| Error::Message(format!("JSON parsing error:\n{path_str}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ExerciseKind::*;
    use serde_json::json;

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
            for slug in crate::fs::sorted_subdirs(Path::new(&exercises_dir)) {
                let path = format!("{exercises_dir}/{slug}/.meta/config.json");
                let e = ExerciseConfig::parse_file(kind, Path::new(&path)).unwrap();
                assert_eq!(e.to_pretty_json(), canonical(&e), "{path}");
            }
        }
    }

    #[test]
    fn parse_file() {
        let (dir, _guard) = crate::test_support::elixir("8447eaeb5ae8bdd0ae94383e6ec5bcfa21a7f993");
        let parse = |kind, path: &str| ExerciseConfig::parse_file(kind, Path::new(path)).unwrap();
        let lasagna = parse(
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

        let darts = parse(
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

    #[test]
    fn round_trips_problem_specifications_slug() {
        let contents = r#"{
  "language": "Scott",
  "slug": "scott",
  "active": true,
  "status": {
    "concept_exercises": false,
    "test_runner": true,
    "representer": false,
    "analyzer": false
  },
  "blurb": "Scott is an unreal programming language.",
  "version": 3,
  "online_editor": {
    "indent_style": "space",
    "indent_size": 2
  },
  "exercises": {
    "practice": [
      {
        "slug": "binary-chop",
        "name": "Binary Search",
        "problem_specifications_slug": "binary-search",
        "uuid": "11111111-1111-4111-8111-111111111111",
        "practices": [],
        "prerequisites": [],
        "difficulty": 3
      },
      {
        "slug": "leap",
        "name": "Leap",
        "uuid": "22222222-2222-4222-8222-222222222222",
        "practices": [],
        "prerequisites": [],
        "difficulty": 1
      }
    ]
  }
}
"#;
        assert_eq!(
            TrackConfig::from_contents(contents)
                .unwrap()
                .to_pretty_json(),
            contents
        );
    }

    #[test]
    fn round_trips_concept_status() {
        let contents = r#"{
  "language": "Scott",
  "slug": "scott",
  "active": true,
  "status": {
    "concept_exercises": false,
    "test_runner": true,
    "representer": false,
    "analyzer": false
  },
  "blurb": "Scott is an unreal programming language.",
  "version": 3,
  "online_editor": {
    "indent_style": "space",
    "indent_size": 2
  },
  "concepts": [
    {
      "uuid": "11111111-1111-4111-8111-111111111111",
      "slug": "basics",
      "name": "Basics"
    },
    {
      "uuid": "22222222-2222-4222-8222-222222222222",
      "slug": "numbers",
      "name": "Numbers",
      "status": "wip"
    }
  ]
}
"#;
        assert_eq!(
            TrackConfig::from_contents(contents)
                .unwrap()
                .to_pretty_json(),
            contents
        );
    }
}
