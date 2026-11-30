//! `configlet create`: add a new exercise, approach or article.

use crate::cli::{CreateOptions, SyncKind, SyncOptions, TestsMode, Verbosity};
use crate::fmt::exercises::{PrettyMode, pretty_exercise_config};
use crate::fmt::track_config::pretty_track_config;
use crate::fmt::{pretty_approaches_config, pretty_articles_config};
use crate::log;
use crate::path::{dir_exists, file_exists, join, join_all};
use crate::sync::metadata::{UpstreamMetadata, parse_metadata_toml};
use crate::sync::probspecs::ProbSpecsDir;
use crate::sync::{TrackExerciseSlugs, sync_impl, to_filepaths};
use crate::types::*;
use crate::uuid::new_uuid;

fn fail(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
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

/// Returns the directory of the exercise `slug` on the track, exiting if it
/// does not exist.
fn exercise_dir(track_dir: &str, slug: &str) -> String {
    let track_config_path = join(track_dir, "config.json");
    let track_config: TrackConfig = parse_file(&track_config_path);
    let slugs = TrackExerciseSlugs::new(&track_config.exercises, "", &track_config_path);
    let kind = if slugs.concept.iter().any(|s| s == slug) {
        "concept"
    } else if slugs.practice.iter().any(|s| s == slug) {
        "practice"
    } else {
        fail(&format!(
            "The `-e, --exercise` option was used to specify an exercise slug, but `{slug}` is not an slug in the \
             track config:\n{track_config_path}"
        ))
    };
    join_all(&[track_dir, "exercises", kind, slug])
}

/// Creates the files of an approach or article, unless they already exist.
fn create_approach_or_article(dir: &str, slug: &str, snippet: &str, title: &str) {
    let slug_dir = join(dir, slug);
    crate::fs::create_dir(&slug_dir);
    let content_path = join(&slug_dir, "content.md");
    if !file_exists(&content_path) {
        crate::fs::write(&content_path, format!("# {title}\n\n"));
    }
    let snippet_path = join(&slug_dir, snippet);
    if !file_exists(&snippet_path) {
        crate::fs::write(&snippet_path, "");
    }
}

fn create_approach(slug: &str, exercise: &str, exercise_dir: &str) {
    let dir = join(exercise_dir, ".approaches");
    crate::fs::create_dir(&dir);
    let config_path = join(&dir, "config.json");
    let mut config: ApproachesConfig = if file_exists(&config_path) {
        parse_file(&config_path)
    } else {
        Default::default()
    };
    let title = kebab_to_title_case(slug);
    if !config.approaches.iter().any(|a| a.slug == slug) {
        config.approaches.push(Approach {
            uuid: new_uuid(),
            slug: slug.into(),
            title: title.clone(),
            ..Default::default()
        });
        crate::fs::write(&config_path, pretty_approaches_config(&config));
    }
    create_approach_or_article(&dir, slug, "snippet.txt", &title);
    println!("Created approach '{slug}' for the exercise '{exercise}'.");
}

fn create_article(slug: &str, exercise: &str, exercise_dir: &str) {
    let dir = join(exercise_dir, ".articles");
    crate::fs::create_dir(&dir);
    let config_path = join(&dir, "config.json");
    let mut config: ArticlesConfig = if file_exists(&config_path) {
        parse_file(&config_path)
    } else {
        Default::default()
    };
    let title = kebab_to_title_case(slug);
    if !config.articles.iter().any(|a| a.slug == slug) {
        config.articles.push(Article {
            uuid: new_uuid(),
            slug: slug.into(),
            title: title.clone(),
            ..Default::default()
        });
        crate::fs::write(&config_path, pretty_articles_config(&config));
    }
    create_approach_or_article(&dir, slug, "snippet.md", &title);
    println!("Created article '{slug}' for the exercise '{exercise}'.");
}

/// Returns the track config, after checking that it has no exercise `slug`.
fn track_config_without_exercise(track_dir: &str, slug: &str) -> (TrackConfig, String) {
    let path = join(track_dir, "config.json");
    let track_config: TrackConfig = parse_file(&path);
    let slugs = TrackExerciseSlugs::new(&track_config.exercises, "", &path);
    for (kind, slugs) in [("concept", &slugs.concept), ("practice", &slugs.practice)] {
        if slugs.iter().any(|s| s == slug) {
            fail(&format!(
                "There already is a {kind} exercise with `{slug}` as the slug in the track config:\n{path}"
            ));
        }
    }
    (track_config, path)
}

/// Creates the exercise files: syncs the docs, filepaths, metadata and tests,
/// creates the files from the track's file patterns, and sets the author.
fn create_files(
    opts: &CreateOptions,
    track_dir: &str,
    slug: &str,
    track_config: &TrackConfig,
    kind: ExerciseKind,
) {
    log::with_verbosity(Verbosity::Quiet, || {
        let sync_opts = SyncOptions {
            exercise: slug.into(),
            offline: opts.offline,
            update: true,
            yes: true,
            scope: SyncKind::ALL.into(),
            tests: TestsMode::Include,
        };
        sync_impl(track_dir, &sync_opts);

        let exercise_dir = join_all(&[track_dir, "exercises", kind.as_str(), slug]);
        let f = &track_config.files;
        let example = if kind == ExerciseKind::Concept {
            &f.exemplar
        } else {
            &f.example
        };
        for patterns in [&f.solution, &f.test, &f.editor, &f.invalidator, example] {
            for file in to_filepaths(patterns, slug) {
                crate::fs::write(&join(&exercise_dir, &file), "");
            }
        }

        if !opts.author.is_empty() {
            let config_path = join_all(&[&exercise_dir, ".meta", "config.json"]);
            let mut config = ExerciseConfig::parse_file(kind, &config_path);
            config.authors.push(opts.author.clone());
            crate::fs::write(
                &config_path,
                pretty_exercise_config(&config, PrettyMode::Fmt),
            );
        }
    });
}

fn create_concept_exercise(opts: &CreateOptions, track_dir: &str) {
    let slug = &opts.concept_exercise;
    let (mut track_config, path) = track_config_without_exercise(track_dir, slug);
    let prob_specs_dir = ProbSpecsDir::new(opts.offline);
    if dir_exists(&join_all(&[prob_specs_dir.path(), "exercises", slug])) {
        fail(&format!(
            "There already is an exercise with `{slug}` as the slug in the problem specifications repo"
        ));
    }
    track_config.exercises.concept.push(ConceptExercise {
        slug: slug.clone(),
        name: title_case_words(&slug.replace('-', " ")),
        uuid: new_uuid(),
        ..Default::default()
    });
    crate::fs::write(&path, pretty_track_config(&track_config));
    let docs_dir = join_all(&[track_dir, "exercises", "concept", slug, ".docs"]);
    crate::fs::write(&join(&docs_dir, "introduction.md"), "");
    crate::fs::write(&join(&docs_dir, "instructions.md"), "");
    create_files(opts, track_dir, slug, &track_config, ExerciseKind::Concept);
    log::normal(format!("Created concept exercise '{slug}'."));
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

fn create_practice_exercise(opts: &CreateOptions, track_dir: &str) {
    let slug = &opts.practice_exercise;
    let (mut track_config, path) = track_config_without_exercise(track_dir, slug);
    let prob_specs_dir = ProbSpecsDir::new(opts.offline);
    let metadata_path = join_all(&[prob_specs_dir.path(), "exercises", slug, "metadata.toml"]);
    let metadata = if file_exists(&metadata_path) {
        parse_metadata_toml(&metadata_path)
    } else {
        UpstreamMetadata {
            title: slug.clone(),
            ..Default::default()
        }
    };
    track_config.exercises.practice.push(PracticeExercise {
        slug: slug.clone(),
        name: metadata.title,
        uuid: new_uuid(),
        difficulty: opts.difficulty.unwrap_or(1),
        ..Default::default()
    });
    crate::fs::write(&path, pretty_track_config(&track_config));
    crate::fs::write(
        &join_all(&[
            track_dir,
            "exercises",
            "practice",
            slug,
            ".docs",
            "instructions.md",
        ]),
        "",
    );
    create_files(opts, track_dir, slug, &track_config, ExerciseKind::Practice);
    log::normal(format!("Created practice exercise '{slug}'."));
}

pub fn create(track_dir: &str, opts: &CreateOptions) {
    if !opts.approach.is_empty() || !opts.article.is_empty() {
        let is_approach = !opts.approach.is_empty();
        let what = if is_approach { "approach" } else { "article" };
        if opts.exercise.is_empty() {
            fail(&format!(
                "Please specify an exercise to create an {what} for, using --exercise <slug>"
            ));
        }
        if is_approach && !opts.article.is_empty() {
            fail("Both --approach and --article were provided. Please specify only one.");
        }
        if opts.difficulty.is_some() {
            fail(if is_approach {
                "The difficulty argument is not supported for approaches"
            } else {
                "The difficulty argument is not supported for articles"
            });
        }
        let dir = exercise_dir(track_dir, &opts.exercise);
        if is_approach {
            create_approach(&opts.approach, &opts.exercise, &dir);
        } else {
            create_article(&opts.article, &opts.exercise, &dir);
        }
    } else if !opts.concept_exercise.is_empty() {
        if opts.difficulty.is_some() {
            fail("The difficulty argument is not supported for concept exercises");
        }
        create_concept_exercise(opts, track_dir);
    } else if !opts.practice_exercise.is_empty() {
        create_practice_exercise(opts, track_dir);
    } else {
        fail(
            "Please specify `--practice-exercise <slug>`, `--concept-exercise <slug>`, `--article <slug>` or \
             `--approach <slug>`",
        );
    }
}
