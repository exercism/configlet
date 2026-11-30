//! The strongly typed track, exercise, approaches and articles config files.

use crate::cli::show_error;
use crate::decode_struct;
use crate::json::Value;
use crate::jsony::{self, Decode, Decoder};
use crate::lint::validators::is_kebab_case;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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
}

impl Decode for Status {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        use Status::*;
        let all = [Missing, Wip, Beta, Active, Deprecated];
        d.enumeration(&all.map(|s| (s.as_str(), s)))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConceptExercise {
    pub slug: String,
    pub name: String,
    pub uuid: String,
    pub concepts: Vec<String>,
    pub prerequisites: Vec<String>,
    pub status: Status,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PracticeExercise {
    pub slug: String,
    pub name: String,
    pub problem_specifications_slug: Option<String>,
    pub uuid: String,
    pub practices: Vec<String>,
    pub prerequisites: Vec<String>,
    pub difficulty: i64,
    pub topics: Option<Vec<String>>,
    pub status: Status,
}

/// Exits with an error if an exercise `slug` in the track config is not kebab-case.
fn check_slug(slug: &str) {
    if !is_kebab_case(slug) {
        eprintln!(
            "Error: the track `config.json` file contains an exercise slug of \"{slug}\", \
             which is not a kebab-case string"
        );
        std::process::exit(1);
    }
}

impl Decode for ConceptExercise {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        let e = d.object(|e: &mut Self, key, d| {
            match key {
                "slug" => e.slug = Decode::decode(d)?,
                "name" => e.name = Decode::decode(d)?,
                "uuid" => e.uuid = Decode::decode(d)?,
                "concepts" => e.concepts = d.set()?,
                "prerequisites" => e.prerequisites = d.set()?,
                "status" => e.status = Decode::decode(d)?,
                _ => return Ok(false),
            }
            Ok(true)
        })?;
        if let Some(e) = &e {
            check_slug(&e.slug);
        }
        Ok(e.unwrap_or_default())
    }
}

impl Decode for PracticeExercise {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        let e = d.object(|e: &mut Self, key, d| {
            match key {
                "slug" => e.slug = Decode::decode(d)?,
                "name" => e.name = Decode::decode(d)?,
                "problem_specifications_slug" | "problemSpecificationsSlug" => {
                    e.problem_specifications_slug = Decode::decode(d)?
                }
                "uuid" => e.uuid = Decode::decode(d)?,
                "practices" => e.practices = d.set()?,
                "prerequisites" => e.prerequisites = d.set()?,
                "difficulty" => e.difficulty = Decode::decode(d)?,
                "topics" => e.topics = if d.eat_null() { None } else { Some(d.set()?) },
                "status" => e.status = Decode::decode(d)?,
                _ => return Ok(false),
            }
            Ok(true)
        })?;
        if let Some(e) = &e {
            check_slug(&e.slug);
        }
        Ok(e.unwrap_or_default())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Exercises {
    pub concept: Vec<ConceptExercise>,
    pub practice: Vec<PracticeExercise>,
    pub foregone: Vec<String>,
}

impl Decode for Exercises {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        d.object(|e: &mut Self, key, d| {
            match key {
                "concept" => e.concept = Decode::decode(d)?,
                "practice" => e.practice = Decode::decode(d)?,
                "foregone" => e.foregone = d.set()?,
                _ => return Ok(false),
            }
            Ok(true)
        })
        .map(Option::unwrap_or_default)
    }
}

#[derive(Clone, Debug, Default)]
pub struct FilePatterns {
    pub solution: Vec<String>,
    pub test: Vec<String>,
    pub exemplar: Vec<String>,
    pub example: Vec<String>,
    pub editor: Vec<String>,
    pub invalidator: Vec<String>,
}

decode_struct!(FilePatterns {
    "solution" => solution,
    "test" => test,
    "exemplar" => exemplar,
    "example" => example,
    "editor" => editor,
    "invalidator" => invalidator,
});

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum IndentStyle {
    #[default]
    Space,
    Tab,
}

impl IndentStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            IndentStyle::Space => "space",
            IndentStyle::Tab => "tab",
        }
    }
}

impl Decode for IndentStyle {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        d.enumeration(&[("space", IndentStyle::Space), ("tab", IndentStyle::Tab)])
    }
}

#[derive(Clone, Debug, Default)]
pub struct OnlineEditor {
    pub indent_style: IndentStyle,
    pub indent_size: i64,
    pub highlightjs_language: String,
}

decode_struct!(OnlineEditor {
    "indent_style" | "indentStyle" => indent_style,
    "indent_size" | "indentSize" => indent_size,
    "highlightjs_language" | "highlightjsLanguage" => highlightjs_language,
});

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub all: Vec<String>,
    pub any: Vec<String>,
    pub not: Vec<String>,
}

decode_struct!(Tags { "all" => all, "any" => any, "not" => not });

impl Tags {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.any.is_empty() && self.not.is_empty()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Concept {
    pub name: String,
    pub slug: String,
    pub uuid: String,
    pub tags: Option<Tags>,
}

decode_struct!(Concept { "name" => name, "slug" => slug, "uuid" => uuid, "tags" => tags });

#[derive(Clone, Debug, Default)]
pub struct KeyFeature {
    pub icon: String,
    pub title: String,
    pub content: String,
}

decode_struct!(KeyFeature { "icon" => icon, "title" => title, "content" => content });

#[derive(Clone, Debug, Default)]
pub struct TestRunner {
    pub average_run_time: i64,
}

decode_struct!(TestRunner { "average_run_time" | "averageRunTime" => average_run_time });

#[derive(Clone, Debug, Default)]
pub struct TrackStatus {
    pub concept_exercises: bool,
    pub test_runner: bool,
    pub representer: bool,
    pub analyzer: bool,
}

decode_struct!(TrackStatus {
    "concept_exercises" | "conceptExercises" => concept_exercises,
    "test_runner" | "testRunner" => test_runner,
    "representer" => representer,
    "analyzer" => analyzer,
});

#[derive(Clone, Debug, Default)]
pub struct TrackConfig {
    pub language: String,
    pub slug: String,
    pub active: bool,
    pub blurb: String,
    pub version: i64,
    pub exercises: Exercises,
    pub files: FilePatterns,
    pub concepts: Vec<Concept>,
    pub test_runner: TestRunner,
    pub online_editor: OnlineEditor,
    pub key_features: Vec<KeyFeature>,
    pub status: TrackStatus,
    pub tags: Vec<String>,
}

impl Decode for TrackConfig {
    fn decode(d: &mut Decoder) -> jsony::Result<Self> {
        d.object(|t: &mut Self, key, d| {
            match key {
                "language" => t.language = Decode::decode(d)?,
                "slug" => t.slug = Decode::decode(d)?,
                "active" => t.active = Decode::decode(d)?,
                "blurb" => t.blurb = Decode::decode(d)?,
                "version" => t.version = Decode::decode(d)?,
                "exercises" => t.exercises = Decode::decode(d)?,
                "files" => t.files = Decode::decode(d)?,
                "concepts" => t.concepts = Decode::decode(d)?,
                "test_runner" | "testRunner" => t.test_runner = Decode::decode(d)?,
                "online_editor" | "onlineEditor" => t.online_editor = Decode::decode(d)?,
                "key_features" | "keyFeatures" => t.key_features = Decode::decode(d)?,
                "status" => t.status = Decode::decode(d)?,
                "tags" => t.tags = d.set()?,
                _ => return Ok(false),
            }
            Ok(true)
        })
        .map(Option::unwrap_or_default)
    }
}

impl TrackConfig {
    /// Parses the contents of a track `config.json` file. A failure here
    /// indicates a bug, because `configlet lint` checks the file first.
    pub fn from_contents(contents: &str) -> TrackConfig {
        jsony::from_str(contents).unwrap_or_else(|e| {
            let details = jsony::located_message(&e, contents);
            show_error(&format!(
                "JSON parsing error:\nconfig.json{details}\n\n{}",
                BUG_NOTICE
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExerciseConfigKey {
    Authors,
    Contributors,
    Files,
    LanguageVersions,
    ForkedFrom,
    TestRunner,
    Representer,
    Icon,
    Blurb,
    Source,
    SourceUrl,
    Custom,
}

impl ExerciseConfigKey {
    fn from_key(key: &str) -> Option<Self> {
        use ExerciseConfigKey::*;
        Some(match key {
            "authors" => Authors,
            "contributors" => Contributors,
            "files" => Files,
            "language_versions" => LanguageVersions,
            "forked_from" => ForkedFrom,
            "test_runner" => TestRunner,
            "representer" => Representer,
            "icon" => Icon,
            "blurb" => Blurb,
            "source" => Source,
            "source_url" => SourceUrl,
            "custom" => Custom,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilesKey {
    Solution,
    Test,
    Exemplar,
    Example,
    Editor,
    Invalidator,
}

impl FilesKey {
    fn from_key(key: &str) -> Option<Self> {
        use FilesKey::*;
        Some(match key {
            "solution" => Solution,
            "test" => Test,
            "exemplar" => Exemplar,
            "example" => Example,
            "editor" => Editor,
            "invalidator" => Invalidator,
            _ => return None,
        })
    }
}

/// The `files` of an exercise `.meta/config.json` file. For a Concept
/// Exercise, `example` holds the `exemplar` files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExerciseFiles {
    pub original_key_order: Vec<FilesKey>,
    pub solution: Vec<String>,
    pub test: Vec<String>,
    pub example: Vec<String>,
    pub editor: Vec<String>,
    pub invalidator: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Representer {
    pub version: i64,
}

decode_struct!(Representer { "version" => version });

/// An exercise `.meta/config.json` file. Only a Concept Exercise has
/// `forked_from`, and only a Practice Exercise has `test_runner`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExerciseConfig {
    pub kind: ExerciseKind,
    /// The keys in the order they appeared in the file, so that `sync` can
    /// write them in the same order.
    pub original_key_order: Vec<ExerciseConfigKey>,
    pub authors: Vec<String>,
    pub contributors: Option<Vec<String>>,
    pub files: ExerciseFiles,
    pub language_versions: String,
    pub forked_from: Option<Vec<String>>,
    pub test_runner: Option<bool>,
    pub representer: Option<Representer>,
    pub icon: String,
    pub blurb: String,
    pub source: Option<String>,
    pub source_url: Option<String>,
    pub custom: Option<Value>,
}

impl ExerciseConfig {
    pub fn new(kind: ExerciseKind) -> Self {
        ExerciseConfig {
            kind,
            original_key_order: vec![],
            authors: vec![],
            contributors: None,
            files: ExerciseFiles::default(),
            language_versions: String::new(),
            forked_from: None,
            test_runner: None,
            representer: None,
            icon: String::new(),
            blurb: String::new(),
            source: None,
            source_url: None,
            custom: None,
        }
    }

    fn decode(d: &mut Decoder, kind: ExerciseKind) -> jsony::Result<Self> {
        let is_concept = kind == ExerciseKind::Concept;
        let mut e = ExerciseConfig::new(kind);
        let found = d.object(|_: &mut (), key, d| {
            e.original_key_order
                .extend(ExerciseConfigKey::from_key(key));
            match key {
                "authors" => e.authors = Decode::decode(d)?,
                "contributors" => e.contributors = Decode::decode(d)?,
                "files" => e.files = decode_files(d, kind)?,
                "language_versions" => e.language_versions = Decode::decode(d)?,
                "forked_from" if is_concept => e.forked_from = Decode::decode(d)?,
                "test_runner" if !is_concept => e.test_runner = Decode::decode(d)?,
                "representer" => e.representer = Decode::decode(d)?,
                "icon" => e.icon = Decode::decode(d)?,
                "blurb" => e.blurb = Decode::decode(d)?,
                "source" => e.source = Decode::decode(d)?,
                "source_url" => e.source_url = Decode::decode(d)?,
                "custom" => e.custom = Decode::decode(d)?,
                _ => return Ok(false),
            }
            Ok(true)
        })?;
        Ok(if found.is_some() {
            e
        } else {
            ExerciseConfig::new(kind)
        })
    }

    /// Parses the exercise config file at `path`, exiting with an error
    /// message if it is not valid JSON.
    pub fn parse_file(kind: ExerciseKind, path: &str) -> Self {
        parse_file_with(path, |d| ExerciseConfig::decode(d, kind))
            .unwrap_or_else(|| ExerciseConfig::new(kind))
    }
}

fn decode_files(d: &mut Decoder, kind: ExerciseKind) -> jsony::Result<ExerciseFiles> {
    let example_key = match kind {
        ExerciseKind::Concept => "exemplar",
        ExerciseKind::Practice => "example",
    };
    d.object(|f: &mut ExerciseFiles, key, d| {
        f.original_key_order.extend(FilesKey::from_key(key));
        match key {
            "solution" => f.solution = Decode::decode(d)?,
            "test" => f.test = Decode::decode(d)?,
            k if k == example_key => f.example = Decode::decode(d)?,
            "editor" => f.editor = Decode::decode(d)?,
            "invalidator" => f.invalidator = Decode::decode(d)?,
            _ => return Ok(false),
        }
        Ok(true)
    })
    .map(Option::unwrap_or_default)
}

#[derive(Clone, Debug, Default)]
pub struct ApproachesIntroduction {
    pub authors: Vec<String>,
    pub contributors: Vec<String>,
}

decode_struct!(ApproachesIntroduction { "authors" => authors, "contributors" => contributors });

#[derive(Clone, Debug, Default)]
pub struct Approach {
    pub uuid: String,
    pub slug: String,
    pub title: String,
    pub blurb: String,
    pub authors: Vec<String>,
    pub contributors: Vec<String>,
    pub tags: Option<Tags>,
}

decode_struct!(Approach {
    "uuid" => uuid,
    "slug" => slug,
    "title" => title,
    "blurb" => blurb,
    "authors" => authors,
    "contributors" => contributors,
    "tags" => tags,
});

#[derive(Clone, Debug, Default)]
pub struct ApproachesConfig {
    pub introduction: ApproachesIntroduction,
    pub approaches: Vec<Approach>,
}

decode_struct!(ApproachesConfig { "introduction" => introduction, "approaches" => approaches });

#[derive(Clone, Debug, Default)]
pub struct Article {
    pub uuid: String,
    pub slug: String,
    pub title: String,
    pub blurb: String,
    pub authors: Vec<String>,
    pub contributors: Vec<String>,
}

decode_struct!(Article {
    "uuid" => uuid,
    "slug" => slug,
    "title" => title,
    "blurb" => blurb,
    "authors" => authors,
    "contributors" => contributors,
});

#[derive(Clone, Debug, Default)]
pub struct ArticlesConfig {
    pub articles: Vec<Article>,
}

decode_struct!(ArticlesConfig { "articles" => articles });

/// Parses the JSON file at `path`. Returns `None` if the file is empty.
/// Exits with an error message if the file cannot be read or decoded.
fn parse_file_with<T>(
    path: &str,
    decode: impl FnOnce(&mut Decoder) -> jsony::Result<T>,
) -> Option<T> {
    let contents = std::fs::read(path).unwrap_or_else(|_| {
        eprintln!("Error: cannot open: {path}");
        std::process::exit(1);
    });
    if contents.is_empty() {
        return None;
    }
    let contents = String::from_utf8_lossy(&contents);
    match decode(&mut Decoder::new(&contents)) {
        Ok(v) => Some(v),
        Err(e) => {
            let details = jsony::located_message(&e, &contents);
            eprintln!("JSON parsing error:\n{path}{details}");
            std::process::exit(1);
        }
    }
}

/// Parses the JSON file at `path` as a `T`. Returns the default `T` if the
/// file is empty. Exits with an error message if the file cannot be read or
/// decoded.
pub fn parse_file<T: Decode + Default>(path: &str) -> T {
    parse_file_with(path, T::decode).unwrap_or_default()
}
