//! The strongly typed track, exercise, approaches and articles config files.
//!
//! Fields are declared in the canonical order, so that `fmt` can serialize
//! these structs directly.

use crate::cli::show_error;
use crate::lint::validators::is_kebab_case;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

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

/// Exits with an error if an exercise slug in the track config is not kebab-case.
fn kebab_case_slug<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let slug = String::deserialize(d)?;
    if !is_kebab_case(&slug) {
        eprintln!(
            "Error: the track `config.json` file contains an exercise slug of \"{slug}\", \
             which is not a kebab-case string"
        );
        std::process::exit(1);
    }
    Ok(slug)
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ConceptExercise {
    #[serde(deserialize_with = "kebab_case_slug")]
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
    #[serde(deserialize_with = "kebab_case_slug")]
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

impl Exercises {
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
    /// Parses the contents of a track `config.json` file. A failure here
    /// indicates a bug, because `configlet lint` checks the file first.
    pub fn from_contents(contents: &str) -> TrackConfig {
        serde_json::from_str(contents).unwrap_or_else(|e| {
            show_error(&format!(
                "JSON parsing error:\nconfig.json: {e}\n\n{BUG_NOTICE}"
            ))
        })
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

    /// Parses the exercise config file at `path`, exiting with an error
    /// message if it is not valid JSON.
    pub fn parse_file(kind: ExerciseKind, path: &str) -> Self {
        match kind {
            ExerciseKind::Concept => ExerciseConfig::Concept(parse_file(path)),
            ExerciseKind::Practice => ExerciseConfig::Practice(parse_file(path)),
        }
    }

    pub fn authors_mut(&mut self) -> &mut Vec<String> {
        match self {
            ExerciseConfig::Concept(c) => &mut c.authors,
            ExerciseConfig::Practice(p) => &mut p.authors,
        }
    }

    /// Returns the config as pretty-printed JSON, omitting optional keys
    /// with empty values.
    pub fn to_pretty_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap() + "\n"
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

/// Returns the contents of the file at `path`, or `None` if it is empty.
/// Exits with an error message if the file cannot be read.
fn read_file(path: &str) -> Option<String> {
    let contents = std::fs::read(path).unwrap_or_else(|_| {
        eprintln!("Error: cannot open: {path}");
        std::process::exit(1);
    });
    (!contents.is_empty()).then(|| String::from_utf8_lossy(&contents).into_owned())
}

/// Decodes `contents` as a `T`, exiting with an error message on failure.
fn decode<T: DeserializeOwned>(path: &str, contents: &str) -> T {
    serde_json::from_str(contents).unwrap_or_else(|e| {
        eprintln!("JSON parsing error:\n{path}: {e}");
        std::process::exit(1);
    })
}

/// Parses the JSON file at `path` as a `T`. Returns the default `T` if the
/// file is empty. Exits with an error message if the file cannot be read or
/// decoded.
pub fn parse_file<T: DeserializeOwned + Default>(path: &str) -> T {
    read_file(path).map_or_else(T::default, |contents| decode(path, &contents))
}
