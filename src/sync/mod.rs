//! `configlet sync`: check or update Practice Exercise docs, metadata and
//! tests from problem-specifications, and exercise filepaths from the track
//! config.

mod docs;
mod filepaths;
pub mod metadata;
pub mod probspecs;
mod tests;

pub use filepaths::to_filepaths;

use crate::cli::{SyncKind, SyncOptions, TestsMode, show_error};
use crate::log;
use crate::path::join;
use crate::types::{Exercises, TrackConfig, parse_file};
use probspecs::ProbSpecsDir;
use std::collections::{BTreeSet, HashMap};
use std::io::IsTerminal;

/// Reads a line from stdin, without the line ending. Exits if stdin is closed.
pub fn read_line() -> String {
    let mut line = String::new();
    match std::io::stdin().read_line(&mut line) {
        Ok(n) if n > 0 => line.trim_end_matches(['\n', '\r']).to_string(),
        _ => show_error("EOF reached"),
    }
}

/// Asks the user whether to sync the given `kind`, and returns true if they confirm.
fn user_says_yes(kind: SyncKind) -> bool {
    crate::fmt::user_says_yes(&format!("sync the above {}", kind.as_str()))
}

fn validate(opts: &SyncOptions) {
    if !opts.update {
        return;
    }
    if opts.yes && opts.scope.contains(&SyncKind::Tests) && opts.tests == TestsMode::Choose {
        show_error(
            "'-y, --yes' was provided to non-interactively update, but tests are in
the syncing scope and the tests updating mode is 'choose'.

You can either:
- use '--tests include' or '--tests exclude' to non-interactively include/exclude
  missing tests
- or narrow the syncing scope via some combination of '--docs', '--filepaths', and
  '--metadata' (removing '--tests' if it was passed)
- or remove '-y, --yes', and update by answering prompts

If no syncing scope option is provided, configlet uses the full syncing scope.
If '--tests' is provided without an argument, configlet uses the 'choose' mode.",
        );
    }
    let needs_interaction = [SyncKind::Docs, SyncKind::Filepaths, SyncKind::Metadata]
        .iter()
        .any(|k| opts.scope.contains(k));
    if !opts.yes && !std::io::stdin().is_terminal() && needs_interaction {
        show_error(
            "configlet ran in a non-interactive context, but interaction was required because
'--update' was passed without '--yes', and at least one of docs, filepaths, and
metadata were in the syncing scope.

You can either:
- keep using configlet non-interactively, and add the '--yes' option to perform
  changes without confirmation
- or keep using configlet non-interactively, and remove the '--update' option so
  that configlet performs no changes
- or run the same command in an interactive terminal, to update by answering
  prompts",
        );
    }
}

/// The slugs of the exercises to operate on, in alphabetical order.
pub struct TrackExerciseSlugs {
    pub concept: Vec<String>,
    /// The Practice Exercises that are not deprecated.
    pub practice: Vec<String>,
}

impl TrackExerciseSlugs {
    /// Returns the exercise slugs on the track. If `user_exercise` is not
    /// empty, returns only that slug. If that exercise is not on the track,
    /// prints an error and exits.
    pub fn new(exercises: &Exercises, user_exercise: &str, track_config_path: &str) -> Self {
        let mut concept: Vec<String> = exercises.concept.iter().map(|e| e.slug.clone()).collect();
        let mut practice: Vec<String> = exercises
            .practice
            .iter()
            .filter(|e| e.status != crate::types::Status::Deprecated)
            .map(|e| e.slug.clone())
            .collect();
        concept.sort();
        practice.sort();
        if user_exercise.is_empty() {
            return TrackExerciseSlugs { concept, practice };
        }
        let only = vec![user_exercise.to_string()];
        if concept.iter().any(|s| s == user_exercise) {
            TrackExerciseSlugs {
                concept: only,
                practice: vec![],
            }
        } else if practice.iter().any(|s| s == user_exercise) {
            TrackExerciseSlugs {
                concept: vec![],
                practice: only,
            }
        } else {
            eprintln!(
                "The `-e, --exercise` option was used to specify an exercise slug, but `{user_exercise}` \
                 is not an slug in the track config:\n{track_config_path}"
            );
            std::process::exit(1);
        }
    }
}

/// Maps a Practice Exercise slug to its `problem_specifications_slug`, for
/// the exercises with a name that differs in problem-specifications.
pub type SpecBySlug = HashMap<String, String>;

fn spec_slug<'a>(spec_by_slug: &'a SpecBySlug, slug: &'a str) -> &'a str {
    spec_by_slug.get(slug).map_or(slug, String::as_str)
}

/// Checks the data in the sync scope, and updates them if `--update` was
/// passed and the user confirms. Returns the kinds of data that are still
/// unsynced.
pub fn sync_impl(track_dir: &str, opts: &SyncOptions) -> BTreeSet<SyncKind> {
    let track_config_path = join(track_dir, "config.json");
    let track_config: TrackConfig = parse_file(&track_config_path);
    let slugs =
        TrackExerciseSlugs::new(&track_config.exercises, &opts.exercise, &track_config_path);
    let spec_by_slug: SpecBySlug = track_config
        .exercises
        .practice
        .iter()
        .filter_map(|e| Some((e.slug.clone(), e.problem_specifications_slug.clone()?)))
        .collect();
    log::detailed(format!(
        "Found {} Concept Exercises and {} Practice Exercises in {track_config_path}",
        slugs.concept.len(),
        slugs.practice.len(),
    ));

    // Don't clone problem-specifications if only `--filepaths` is given.
    let prob_specs_dir = if opts.scope == BTreeSet::from([SyncKind::Filepaths]) {
        ProbSpecsDir::unused()
    } else {
        ProbSpecsDir::new(opts.offline)
    };
    let ps_exercises_dir = join(prob_specs_dir.path(), "exercises");
    let exercises_dir = join(track_dir, "exercises");
    let practice_dir = join(&exercises_dir, "practice");

    log::normal("Checking exercises...");

    let mut unsynced = BTreeSet::new();
    for kind in &opts.scope {
        let synced = match kind {
            SyncKind::Docs => docs::check_or_update(
                opts,
                &slugs.practice,
                &practice_dir,
                &ps_exercises_dir,
                &spec_by_slug,
            ),
            SyncKind::Metadata => metadata::check_or_update(
                opts,
                &slugs.practice,
                &practice_dir,
                &ps_exercises_dir,
                &spec_by_slug,
            ),
            SyncKind::Filepaths => filepaths::check_or_update(
                opts,
                &slugs,
                &track_config.files,
                &practice_dir,
                &join(&exercises_dir, "concept"),
            ),
            SyncKind::Tests => {
                tests::check_or_update(track_dir, opts, &prob_specs_dir, &spec_by_slug)
            }
        };
        if !synced {
            unsynced.insert(*kind);
        }
    }
    unsynced
}

pub fn sync(track_dir: &str, opts: &SyncOptions) {
    validate(opts);
    let unsynced = sync_impl(track_dir, opts);
    if !unsynced.is_empty() {
        for kind in &unsynced {
            let explanation = match kind {
                SyncKind::Docs => "have unsynced docs",
                SyncKind::Filepaths => "have unsynced filepaths",
                SyncKind::Metadata => "have unsynced metadata",
                SyncKind::Tests => "are missing test cases",
            };
            log::normal(format!("[warn] some exercises {explanation}"));
        }
        std::process::exit(1);
    }
    let wording = if opts.exercise.is_empty() {
        "Every exercise".to_string()
    } else {
        format!("The `{}` exercise", opts.exercise)
    };
    if opts.scope.len() == SyncKind::ALL.len() {
        log::normal(format!(
            "{wording} has up-to-date docs, filepaths, metadata, and tests!"
        ));
    } else {
        for kind in &opts.scope {
            log::normal(format!("{wording} has up-to-date {}!", kind.as_str()));
        }
    }
}

/// Returns the padding that aligns a slug in an "unsynced" message with the
/// slug in an "up-to-date" message.
fn padding() -> &'static str {
    if log::verbosity() == crate::cli::Verbosity::Detailed {
        "  "
    } else {
        ""
    }
}
