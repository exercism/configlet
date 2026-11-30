//! `configlet create`: add a new exercise, approach or article.

use crate::cli::{CreateOptions, SyncKind, SyncOptions, TestsMode, Verbosity};
use crate::config::*;
use crate::error::{Error, Result};
use crate::log;
use crate::probspecs::ProbSpecsDir;
use crate::sync::metadata::UpstreamMetadata;
use crate::sync::{sync_impl, to_filepaths};
use crate::uuid::new_uuid;
use std::path::{Path, PathBuf};

fn fail<T>(msg: impl Into<String>) -> Result<T> {
    Err(Error::Message(msg.into()))
}

fn kebab_to_title_case(slug: &str) -> String {
    let mut result = String::with_capacity(slug.len());
    let mut capitalize_next = true;
    for c in slug.chars() {
        if c == '-' {
            result.push(' ');
            capitalize_next = true;
        } else {
            result.push(if capitalize_next {
                c.to_ascii_uppercase()
            } else {
                c
            });
            capitalize_next = false;
        }
    }
    result
}

/// Returns the track config and its path.
fn read_track_config(track_dir: &Path) -> Result<(TrackConfig, PathBuf)> {
    let path = track_dir.join("config.json");
    Ok((TrackConfig::read(&path)?, path))
}

/// Returns the directory of the exercise `slug` on the track.
fn exercise_dir(track_dir: &Path, slug: &str) -> Result<PathBuf> {
    let (track_config, path) = read_track_config(track_dir)?;
    let slugs = track_config.exercises.slugs("", &path)?;
    let Some((kind, _)) = slugs.iter().find(|&(_, s)| s == slug) else {
        return fail(format!(
            "The `-e, --exercise` option was used to specify an exercise slug, but `{slug}` is not an slug in the \
             track config:\n{}",
            path.display()
        ));
    };
    Ok(track_dir.join("exercises").join(kind.as_str()).join(slug))
}

/// Adds an approach or article to the exercise, and creates its files.
/// Leaves anything that already exists as it is.
fn create_document(kind: DocumentKind, slug: &str, exercise: &str, exercise_dir: &Path) -> Result {
    let dir = exercise_dir.join(kind.dir());
    crate::fs::create_dir(&dir)?;
    let config_path = dir.join("config.json");
    let title = kebab_to_title_case(slug);
    let new_uuid = new_uuid()?;
    let contents = match kind {
        DocumentKind::Approaches => {
            let mut config: ApproachesConfig = parse_file_if_present(&config_path)?;
            let exists = config.approaches.iter().any(|a| a.slug == slug);
            (!exists).then(|| {
                config.approaches.push(Approach {
                    uuid: new_uuid,
                    slug: slug.into(),
                    title: title.clone(),
                    ..Default::default()
                });
                to_pretty_json(&config)
            })
        }
        DocumentKind::Articles => {
            let mut config: ArticlesConfig = parse_file_if_present(&config_path)?;
            let exists = config.articles.iter().any(|a| a.slug == slug);
            (!exists).then(|| {
                config.articles.push(Article {
                    uuid: new_uuid,
                    slug: slug.into(),
                    title: title.clone(),
                    ..Default::default()
                });
                to_pretty_json(&config)
            })
        }
    };
    if let Some(contents) = contents {
        crate::fs::write(&config_path, contents)?;
    }
    let slug_dir = dir.join(slug);
    crate::fs::create_dir(&slug_dir)?;
    let files = [
        ("content.md", format!("# {title}\n\n")),
        (kind.snippet(), String::new()),
    ];
    for (file, contents) in files {
        let path = slug_dir.join(file);
        if !path.is_file() {
            crate::fs::write(&path, contents)?;
        }
    }
    println!(
        "Created {} '{slug}' for the exercise '{exercise}'.",
        kind.name()
    );
    Ok(())
}

/// Parses the JSON file at `path`, or returns the default if there is no file.
fn parse_file_if_present<T: serde::de::DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if path.is_file() {
        parse_file(path)
    } else {
        Ok(T::default())
    }
}

/// Returns the track config and its path, after checking that it has no
/// exercise `slug`.
fn track_config_without_exercise(track_dir: &Path, slug: &str) -> Result<(TrackConfig, PathBuf)> {
    let (track_config, path) = read_track_config(track_dir)?;
    let slugs = track_config.exercises.slugs("", &path)?;
    if let Some((kind, _)) = slugs.iter().find(|&(_, s)| s == slug) {
        return fail(format!(
            "There already is a {} exercise with `{slug}` as the slug in the track config:\n{}",
            kind.as_str(),
            path.display()
        ));
    }
    Ok((track_config, path))
}

/// Creates the exercise files: syncs the docs, filepaths, metadata and tests,
/// creates the files from the track's file patterns, and sets the author.
fn create_files(
    opts: &CreateOptions,
    track_dir: &Path,
    slug: &str,
    track_config: &TrackConfig,
    kind: ExerciseKind,
    prob_specs: ProbSpecsDir,
) -> Result {
    log::with_verbosity(Verbosity::Quiet, || {
        let sync_opts = SyncOptions {
            exercise: slug.into(),
            offline: opts.offline,
            update: true,
            yes: true,
            scope: SyncKind::ALL.into(),
            tests: TestsMode::Include,
        };
        sync_impl(track_dir, &sync_opts, Some(prob_specs))?;

        let exercise_dir = track_dir.join("exercises").join(kind.as_str()).join(slug);
        let f = &track_config.files;
        let example = match kind {
            ExerciseKind::Concept => &f.exemplar,
            ExerciseKind::Practice => &f.example,
        };
        for patterns in [&f.solution, &f.test, &f.editor, &f.invalidator, example] {
            for file in to_filepaths(patterns, slug) {
                crate::fs::write(&exercise_dir.join(file), "")?;
            }
        }

        if !opts.author.is_empty() {
            let config_path = exercise_dir.join(".meta").join("config.json");
            let mut config = ExerciseConfig::parse_file(kind, &config_path)?;
            config.authors_mut().push(opts.author.clone());
            crate::fs::write(&config_path, config.to_pretty_json())?;
        }
        Ok(())
    })
}

fn create_concept_exercise(opts: &CreateOptions, track_dir: &Path) -> Result {
    let slug = &opts.concept_exercise;
    let (mut track_config, path) = track_config_without_exercise(track_dir, slug)?;
    let prob_specs = ProbSpecsDir::new(opts.offline)?;
    if prob_specs.exercises_dir().join(slug).is_dir() {
        return fail(format!(
            "There already is an exercise with `{slug}` as the slug in the problem specifications repo"
        ));
    }
    track_config.exercises.concept.push(ConceptExercise {
        slug: slug.clone(),
        name: title_case_words(&slug.replace('-', " ")),
        uuid: new_uuid()?,
        ..Default::default()
    });
    crate::fs::write(&path, track_config.to_pretty_json())?;
    let docs_dir = track_dir
        .join("exercises")
        .join("concept")
        .join(slug)
        .join(".docs");
    crate::fs::write(&docs_dir.join("introduction.md"), "")?;
    crate::fs::write(&docs_dir.join("instructions.md"), "")?;
    create_files(
        opts,
        track_dir,
        slug,
        &track_config,
        ExerciseKind::Concept,
        prob_specs,
    )?;
    log::normal(format!("Created concept exercise '{slug}'."));
    Ok(())
}

/// Capitalizes the first letter of each word, like Nim's `unicode.title`.
fn title_case_words(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut first = true;
    for c in s.chars() {
        if first && !c.is_whitespace() {
            result.extend(c.to_uppercase());
        } else {
            result.push(c);
        }
        first = c.is_whitespace();
    }
    result
}

fn create_practice_exercise(opts: &CreateOptions, track_dir: &Path) -> Result {
    let slug = &opts.practice_exercise;
    let (mut track_config, path) = track_config_without_exercise(track_dir, slug)?;
    let prob_specs = ProbSpecsDir::new(opts.offline)?;
    let metadata_path = prob_specs.exercises_dir().join(slug).join("metadata.toml");
    let metadata = if metadata_path.is_file() {
        UpstreamMetadata::read(&metadata_path)?
    } else {
        UpstreamMetadata {
            title: slug.clone(),
            ..Default::default()
        }
    };
    track_config.exercises.practice.push(PracticeExercise {
        slug: slug.clone(),
        name: metadata.title,
        uuid: new_uuid()?,
        difficulty: opts.difficulty.unwrap_or(1),
        ..Default::default()
    });
    crate::fs::write(&path, track_config.to_pretty_json())?;
    let docs_dir = track_dir
        .join("exercises")
        .join("practice")
        .join(slug)
        .join(".docs");
    crate::fs::write(&docs_dir.join("instructions.md"), "")?;
    create_files(
        opts,
        track_dir,
        slug,
        &track_config,
        ExerciseKind::Practice,
        prob_specs,
    )?;
    log::normal(format!("Created practice exercise '{slug}'."));
    Ok(())
}

pub fn create(track_dir: &Path, opts: &CreateOptions) -> Result {
    if !opts.approach.is_empty() || !opts.article.is_empty() {
        let (kind, slug) = if opts.approach.is_empty() {
            (DocumentKind::Articles, &opts.article)
        } else {
            (DocumentKind::Approaches, &opts.approach)
        };
        if opts.exercise.is_empty() {
            return fail(format!(
                "Please specify an exercise to create an {} for, using --exercise <slug>",
                kind.name()
            ));
        }
        if kind == DocumentKind::Approaches && !opts.article.is_empty() {
            return fail("Both --approach and --article were provided. Please specify only one.");
        }
        if opts.difficulty.is_some() {
            return fail(format!(
                "The difficulty argument is not supported for {}",
                kind.key()
            ));
        }
        let dir = exercise_dir(track_dir, &opts.exercise)?;
        create_document(kind, slug, &opts.exercise, &dir)
    } else if !opts.concept_exercise.is_empty() {
        if opts.difficulty.is_some() {
            return fail("The difficulty argument is not supported for concept exercises");
        }
        create_concept_exercise(opts, track_dir)
    } else if !opts.practice_exercise.is_empty() {
        create_practice_exercise(opts, track_dir)
    } else {
        fail(
            "Please specify `--practice-exercise <slug>`, `--concept-exercise <slug>`, `--article <slug>` or \
             `--approach <slug>`",
        )
    }
}
