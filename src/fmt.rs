//! `configlet fmt`: format the track and exercise `config.json` files.

use crate::cli::UpdateOptions;
use crate::config::{
    ApproachesConfig, ArticlesConfig, ExerciseConfig, ExerciseKind, ExerciseSlugs, TrackConfig,
    parse_file, to_pretty_json,
};
use crate::error::{Error, Result};
use crate::{fs, log};
use std::path::{Path, PathBuf};

enum Document {
    TrackConfig,
    Exercise(ExerciseKind),
    Approaches,
    Articles,
}

impl Document {
    /// Returns the contents of the file at `path` in the canonical form.
    fn format(&self, path: &Path) -> Result<String> {
        Ok(match self {
            Document::TrackConfig => TrackConfig::from_contents(&fs::read(path)?)?.to_pretty_json(),
            Document::Exercise(kind) => ExerciseConfig::parse_file(*kind, path)?.to_pretty_json(),
            Document::Approaches => to_pretty_json(&parse_file::<ApproachesConfig>(path)?),
            Document::Articles => to_pretty_json(&parse_file::<ArticlesConfig>(path)?),
        })
    }
}

/// Returns each config file to format, with its kind.
fn config_paths(
    slugs: &ExerciseSlugs,
    track_dir: &Path,
    opts: &UpdateOptions,
) -> Vec<(Document, PathBuf)> {
    let mut paths = Vec::new();
    if opts.exercise.is_empty() {
        paths.push((Document::TrackConfig, track_dir.join("config.json")));
    }
    for (kind, slug) in slugs.iter() {
        let dir = track_dir.join("exercises").join(kind.as_str()).join(slug);
        paths.push((
            Document::Exercise(kind),
            dir.join(".meta").join("config.json"),
        ));
        for (doc, subdir) in [
            (Document::Approaches, ".approaches"),
            (Document::Articles, ".articles"),
        ] {
            let path = dir.join(subdir).join("config.json");
            if path.is_file() {
                paths.push((doc, path));
            }
        }
    }
    paths
}

/// Returns the path and formatted contents of each config file that is not
/// already formatted. `track_dir_arg` is the track directory as the user
/// gave it.
fn unformatted(
    slugs: &ExerciseSlugs,
    track_dir: &Path,
    track_dir_arg: &str,
    opts: &UpdateOptions,
) -> Result<Vec<(PathBuf, String)>> {
    let mut result = Vec::new();
    for (doc, path) in config_paths(slugs, track_dir, opts) {
        let formatted = doc.format(&path)?;
        let relative = path.strip_prefix(track_dir).unwrap_or(&path).display();
        if fs::has_contents(&path, &formatted) {
            log::detailed(format!("Already formatted: {relative}"));
        } else {
            if result.is_empty() {
                log::normal(format!("The below paths are relative to '{track_dir_arg}'"));
            }
            log::normal(format!("Not formatted: {relative}"));
            result.push((path, formatted));
        }
    }
    Ok(result)
}

pub fn fmt(track_dir: &Path, track_dir_arg: &str, opts: &UpdateOptions) -> Result {
    let track_config_path = track_dir.join("config.json");
    let track_config = TrackConfig::read(&track_config_path)?;
    log::normal(format!(
        "Found {} Concept Exercises and {} Practice Exercises in {}",
        track_config.exercises.concept.len(),
        track_config.exercises.practice.len(),
        track_config_path.display()
    ));
    let slugs = track_config
        .exercises
        .slugs(&opts.exercise, &track_config_path)?;
    log::normal(
        "Looking for exercises that lack a formatted '.meta/config.json', '.approaches/config.json'\n\
         or '.articles/config.json' file...",
    );
    let files = unformatted(&slugs, track_dir, track_dir_arg, opts)?;
    if files.is_empty() {
        let wording = if opts.exercise.is_empty() {
            "Every".into()
        } else {
            format!("The `{}`", opts.exercise)
        };
        log::normal(format!("{wording} exercise config is already formatted!"));
        return Ok(());
    }
    let s = if opts.exercise.is_empty() { "s" } else { "" };
    let question = format!("Format the above file{s}");
    if !crate::prompt::should_update(opts.update, opts.yes, &question)? {
        return Err(Error::Failed);
    }
    for (path, contents) in &files {
        log::detailed(format!("Writing formatted: {}", path.display()));
        fs::write(path, contents)?;
    }
    let s = if files.len() > 1 { "s" } else { "" };
    log::normal(format!("Formatted {} file{s}", files.len()));
    Ok(())
}
