//! `configlet fmt`: format the track and exercise `config.json` files.

mod approaches_and_articles;
pub mod exercises;
pub mod track_config;

pub use approaches_and_articles::{pretty_approaches_config, pretty_articles_config};

use crate::cli::UpdateOptions;
use crate::path::{file_exists, join, join_all, relative};
use crate::sync::{TrackExerciseSlugs, read_line};
use crate::types::{ApproachesConfig, ArticlesConfig, ExerciseKind, TrackConfig, parse_file};
use crate::{fs, log};

enum Document {
    TrackConfig,
    Exercise(ExerciseKind),
    Approaches,
    Articles,
}

/// Returns each config file to format, with its kind.
fn config_paths(
    slugs: &TrackExerciseSlugs,
    track_dir: &str,
    opts: &UpdateOptions,
) -> Vec<(Document, String)> {
    let mut paths = Vec::new();
    if opts.exercise.is_empty() {
        paths.push((Document::TrackConfig, join(track_dir, "config.json")));
    }
    for (kind, slugs) in [
        (ExerciseKind::Concept, &slugs.concept),
        (ExerciseKind::Practice, &slugs.practice),
    ] {
        for slug in slugs {
            let dir = join_all(&[track_dir, "exercises", kind.as_str(), slug]);
            paths.push((
                Document::Exercise(kind),
                join_all(&[&dir, ".meta", "config.json"]),
            ));
            for (doc, subdir) in [
                (Document::Approaches, ".approaches"),
                (Document::Articles, ".articles"),
            ] {
                let path = join_all(&[&dir, subdir, "config.json"]);
                if file_exists(&path) {
                    paths.push((doc, path));
                }
            }
        }
    }
    paths
}

fn format(doc: &Document, path: &str) -> String {
    match doc {
        Document::TrackConfig => {
            track_config::pretty_track_config(&TrackConfig::from_contents(&fs::read(path)))
        }
        Document::Exercise(kind) => exercises::format_exercise_config_file(*kind, path),
        Document::Approaches => pretty_approaches_config(&parse_file::<ApproachesConfig>(path)),
        Document::Articles => pretty_articles_config(&parse_file::<ArticlesConfig>(path)),
    }
}

/// Returns the path and formatted contents of each config file that is not
/// already formatted.
fn unformatted(
    slugs: &TrackExerciseSlugs,
    track_dir: &str,
    opts: &UpdateOptions,
) -> Vec<(String, String)> {
    let mut result = Vec::new();
    for (doc, path) in config_paths(slugs, track_dir, opts) {
        let formatted = format(&doc, &path);
        let relative = relative(&path, track_dir);
        if std::fs::read(&path).is_ok_and(|c| c == formatted.as_bytes()) {
            log::detailed(format!("Already formatted: {relative}"));
        } else {
            if result.is_empty() {
                log::normal(format!("The below paths are relative to '{track_dir}'"));
            }
            log::normal(format!("Not formatted: {relative}"));
            result.push((path, formatted));
        }
    }
    result
}

/// Asks the user whether to write the files, and returns true if they confirm.
pub fn user_says_yes(question: &str) -> bool {
    loop {
        eprint!("{question} ([y]es/[n]o)? ");
        match read_line().to_lowercase().as_str() {
            "y" | "yes" => return true,
            "n" | "no" => return false,
            _ => eprintln!("Unrecognized response. Please answer [y]es or [n]o."),
        }
    }
}

pub fn fmt(track_dir: &str, opts: &UpdateOptions) {
    let track_config_path = join(track_dir, "config.json");
    let track_config: TrackConfig = parse_file(&track_config_path);
    log::normal(format!(
        "Found {} Concept Exercises and {} Practice Exercises in {track_config_path}",
        track_config.exercises.concept.len(),
        track_config.exercises.practice.len(),
    ));
    let slugs =
        TrackExerciseSlugs::new(&track_config.exercises, &opts.exercise, &track_config_path);
    log::normal(
        "Looking for exercises that lack a formatted '.meta/config.json', '.approaches/config.json'\n\
         or '.articles/config.json' file...",
    );
    let files = unformatted(&slugs, track_dir, opts);
    if files.is_empty() {
        let wording = if opts.exercise.is_empty() {
            "Every".into()
        } else {
            format!("The `{}`", opts.exercise)
        };
        log::normal(format!("{wording} exercise config is already formatted!"));
        return;
    }
    let s = if opts.exercise.is_empty() { "s" } else { "" };
    if !opts.update || !(opts.yes || user_says_yes(&format!("Format the above file{s}"))) {
        std::process::exit(1);
    }
    for (path, contents) in &files {
        log::detailed(format!("Writing formatted: {path}"));
        fs::write(path, contents);
    }
    let s = if files.len() > 1 { "s" } else { "" };
    log::normal(format!("Formatted {} file{s}", files.len()));
}
