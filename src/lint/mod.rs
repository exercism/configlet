//! `configlet lint`: check the track configuration for correctness.

mod approaches_and_articles;
pub mod checks;
mod exercises;
mod track_config;

use crate::config::ExerciseKind;
use crate::error::{Error, Result};
use crate::log::{COLOR_STDOUT, RED, YELLOW, colored};
use checks::is_empty_or_whitespace;
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Display;
use std::path::Path;

const URL: &str = "https://exercism.org/docs/building/configlet/lint";

pub fn lint(track_dir: &Path) -> Result {
    println!(
        "The lint command is under development.
To check your track using the latest linting rules,
please regularly update configlet and re-run this command.
"
    );
    let mut l = Linter::default();
    track_config::check(&mut l, track_dir)?;
    for kind in [ExerciseKind::Concept, ExerciseKind::Practice] {
        exercises::check_docs(&mut l, track_dir, kind);
    }
    exercises::check_concept_docs(&mut l, track_dir);
    exercises::check_concept_links(&mut l, track_dir)?;
    exercises::check_concept_configs(&mut l, track_dir)?;
    for kind in [ExerciseKind::Concept, ExerciseKind::Practice] {
        exercises::check_configs(&mut l, track_dir, kind)?;
    }
    approaches_and_articles::check(&mut l, track_dir)?;
    exercises::check_shared_docs(&mut l, track_dir);
    exercises::check_track_docs(&mut l, track_dir);
    if l.errors > 0 {
        println!(
            "Configlet detected at least one problem.
For more information on resolving the problems, please see the documentation:
{URL}"
        );
        return Err(Error::Failed);
    }
    println!(
        "Basic linting finished successfully:
- config.json exists and is valid JSON
- config.json has these valid fields:
    language, slug, active, blurb, version, status, online_editor, key_features, tags
- Every concept has the required .md files
- Every concept has a valid links.json file
- Every concept has a valid .meta/config.json file
- Every concept exercise has the required .md files
- Every concept exercise has a valid .meta/config.json file
- Every practice exercise has the required .md files
- Every practice exercise has a valid .meta/config.json file
- Every approach and article is valid
- Required track docs are present
- Required shared exercise docs are present"
    );
    if l.warned {
        println!();
        print_warning(
            "Configlet produced at least one warning.
These warnings might become errors in a future configlet release.
For more information, please see the documentation:",
        );
        println!("{URL}");
    }
    Ok(())
}

fn print_warning(msg: &str) {
    if *COLOR_STDOUT {
        println!("{}", colored(msg, YELLOW, true));
    } else {
        println!("Warning: {msg}");
    }
}

/// Prints each problem it finds in a track, and counts them.
#[derive(Default)]
pub struct Linter {
    errors: usize,
    warned: bool,
    /// Every UUID on the track, which must all be different.
    seen_uuids: HashSet<String>,
}

impl Linter {
    /// Prints an error about the file or directory at `path`, and returns
    /// false.
    fn fail_at(&mut self, path: impl Display, description: &str, annotation: &str) -> bool {
        let prefix = format!("{description}:");
        println!("{}", colored(&prefix, RED, *COLOR_STDOUT));
        println!("{path}");
        if !annotation.is_empty() {
            if *COLOR_STDOUT {
                println!("{}", colored(annotation, YELLOW, true));
            } else {
                println!("{prefix}{annotation}");
            }
        }
        println!();
        self.errors += 1;
        false
    }

    /// Prints a warning, followed by `extra` on its own line.
    fn warn(&mut self, msg: &str, extra: &str) {
        print_warning(msg);
        println!("{extra}\n");
        self.warned = true;
    }

    fn file<'a>(&'a mut self, path: &'a Path) -> FileLinter<'a> {
        FileLinter { linter: self, path }
    }

    /// Parses the JSON file at `path`, printing an error if it is missing,
    /// empty or invalid.
    fn parse_json_file(&mut self, path: &Path, allow_empty_array: bool) -> Result<Option<Value>> {
        if !self.file_exists(path) {
            return Ok(None);
        }
        let contents = crate::fs::read(path)?;
        if is_empty_or_whitespace(&contents) {
            let msg = if allow_empty_array {
                "File is empty, but must contain at least the empty array, `[]`"
            } else {
                "File is empty"
            };
            self.fail_at(path.display(), msg, "");
            return Ok(None);
        }
        let json = serde_json::from_str(&contents);
        Ok(json
            .map_err(|e| self.fail_at(format!("{}: {e}", path.display()), "JSON parsing error", ""))
            .ok())
    }

    /// Returns true if `path` is a file. Otherwise prints an error.
    fn file_exists(&mut self, path: &Path) -> bool {
        path.is_file() || self.fail_at(path.display(), "Missing file", "")
    }

    /// Checks that every file in `files` exists in `dir`.
    fn dir_contains(&mut self, dir: &Path, files: &[&str]) {
        if !dir.is_dir() {
            self.fail_at(dir.display(), "Missing directory", "");
            return;
        }
        for file in files {
            self.file_exists(&dir.join(file));
        }
    }

    /// Checks that every file in `files` exists in every subdirectory of `dir`.
    fn subdirs_contain(&mut self, dir: &Path, files: &[&str]) {
        for subdir in crate::fs::sorted_subdirs(dir) {
            for file in files {
                self.file_exists(&dir.join(&subdir).join(file));
            }
        }
    }
}

/// A `Linter` that is checking the JSON file at `path`.
pub struct FileLinter<'a> {
    linter: &'a mut Linter,
    path: &'a Path,
}

impl FileLinter<'_> {
    /// Prints an error about the file, and returns false.
    fn fail(&mut self, description: &str) -> bool {
        self.fail_with(description, "")
    }

    /// Prints an error about the file with an annotation, and returns false.
    fn fail_with(&mut self, description: &str, annotation: &str) -> bool {
        self.linter
            .fail_at(self.path.display(), description, annotation)
    }

    fn warn(&mut self, msg: &str, extra: &str) {
        self.linter.warn(msg, extra);
    }
}
