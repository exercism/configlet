//! `configlet sync`: check or update Practice Exercise docs, metadata and
//! tests from problem-specifications, and exercise filepaths from the track
//! config.

mod docs;
mod filepaths;
pub mod metadata;
mod tests;

pub use filepaths::to_filepaths;

use crate::cli::{SyncKind, SyncOptions, TestsMode, Verbosity};
use crate::config::{ExerciseSlugs, FilePatterns, TrackConfig};
use crate::error::{Error, Result};
use crate::log;
use crate::probspecs::ProbSpecsDir;
use std::collections::{BTreeSet, HashMap};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

fn validate(opts: &SyncOptions) -> Result {
    if !opts.update {
        return Ok(());
    }
    if opts.yes && opts.scope.contains(&SyncKind::Tests) && opts.tests == TestsMode::Choose {
        return Err(Error::Usage(
            "'-y, --yes' was provided to non-interactively update, but tests are in
the syncing scope and the tests updating mode is 'choose'.

You can either:
- use '--tests include' or '--tests exclude' to non-interactively include/exclude
  missing tests
- or narrow the syncing scope via some combination of '--docs', '--filepaths', and
  '--metadata' (removing '--tests' if it was passed)
- or remove '-y, --yes', and update by answering prompts

If no syncing scope option is provided, configlet uses the full syncing scope.
If '--tests' is provided without an argument, configlet uses the 'choose' mode."
                .into(),
        ));
    }
    let needs_interaction = [SyncKind::Docs, SyncKind::Filepaths, SyncKind::Metadata]
        .iter()
        .any(|k| opts.scope.contains(k));
    if !opts.yes && !std::io::stdin().is_terminal() && needs_interaction {
        return Err(Error::Usage(
            "configlet ran in a non-interactive context, but interaction was required because
'--update' was passed without '--yes', and at least one of docs, filepaths, and
metadata were in the syncing scope.

You can either:
- keep using configlet non-interactively, and add the '--yes' option to perform
  changes without confirmation
- or keep using configlet non-interactively, and remove the '--update' option so
  that configlet performs no changes
- or run the same command in an interactive terminal, to update by answering
  prompts"
                .into(),
        ));
    }
    Ok(())
}

/// What every kind of sync needs to know.
struct Context<'a> {
    opts: &'a SyncOptions,
    track_dir: &'a Path,
    slugs: ExerciseSlugs,
    patterns: FilePatterns,
    /// Maps a Practice Exercise slug to its `problem_specifications_slug`,
    /// for the exercises with a name that differs in problem-specifications.
    spec_slugs: HashMap<String, String>,
    prob_specs: ProbSpecsDir,
}

impl Context<'_> {
    fn exercise_dir(&self, kind: crate::config::ExerciseKind, slug: &str) -> PathBuf {
        self.track_dir
            .join("exercises")
            .join(kind.as_str())
            .join(slug)
    }

    fn practice_dir(&self, slug: &str) -> PathBuf {
        self.exercise_dir(crate::config::ExerciseKind::Practice, slug)
    }

    /// Returns the name of the Practice Exercise `slug` in problem-specifications.
    fn spec_slug<'a>(&'a self, slug: &'a str) -> &'a str {
        self.spec_slugs.get(slug).map_or(slug, String::as_str)
    }

    /// Returns the problem-specifications directory of the Practice Exercise `slug`.
    fn spec_dir(&self, slug: &str) -> PathBuf {
        self.prob_specs.exercises_dir().join(self.spec_slug(slug))
    }

    /// Returns true if `--update` was given, and either `--yes` was given
    /// or the user agrees to sync `kind`.
    fn should_update(&self, kind: SyncKind) -> Result<bool> {
        let question = format!("sync the above {}", kind.as_str());
        crate::prompt::should_update(self.opts.update, self.opts.yes, &question)
    }
}

/// Checks the data in the sync scope, and updates them if `--update` was
/// passed and the user confirms. Returns the kinds of data that are still
/// unsynced. If `prob_specs` is `None`, it uses the cached
/// problem-specifications repo, after updating it.
pub fn sync_impl(
    track_dir: &Path,
    opts: &SyncOptions,
    prob_specs: Option<ProbSpecsDir>,
) -> Result<BTreeSet<SyncKind>> {
    let track_config_path = track_dir.join("config.json");
    let track_config = TrackConfig::read(&track_config_path)?;
    let slugs = track_config
        .exercises
        .slugs(&opts.exercise, &track_config_path)?;
    let spec_slugs = track_config
        .exercises
        .practice
        .into_iter()
        .filter_map(|e| Some((e.slug, e.problem_specifications_slug?)))
        .collect();
    log::detailed(format!(
        "Found {} Concept Exercises and {} Practice Exercises in {}",
        slugs.concept.len(),
        slugs.practice.len(),
        track_config_path.display()
    ));

    let prob_specs = match prob_specs {
        Some(dir) => dir,
        // Don't clone problem-specifications if only `--filepaths` is given.
        None if opts.scope == BTreeSet::from([SyncKind::Filepaths]) => ProbSpecsDir::unused(),
        None => ProbSpecsDir::new(opts.offline)?,
    };
    let ctx = Context {
        opts,
        track_dir,
        slugs,
        patterns: track_config.files,
        spec_slugs,
        prob_specs,
    };

    log::normal("Checking exercises...");

    let mut unsynced = BTreeSet::new();
    for &kind in &opts.scope {
        let synced = match kind {
            SyncKind::Docs => docs::check_or_update(&ctx)?,
            SyncKind::Metadata => metadata::check_or_update(&ctx)?,
            SyncKind::Filepaths => filepaths::check_or_update(&ctx)?,
            SyncKind::Tests => tests::check_or_update(&ctx)?,
        };
        if !synced {
            unsynced.insert(kind);
        }
    }
    Ok(unsynced)
}

pub fn sync(track_dir: &Path, opts: &SyncOptions) -> Result {
    validate(opts)?;
    let unsynced = sync_impl(track_dir, opts, None)?;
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
        return Err(Error::Failed);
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
    Ok(())
}

/// Returns the padding that aligns a slug in an "unsynced" message with the
/// slug in an "up-to-date" message.
fn padding() -> &'static str {
    if log::verbosity() == Verbosity::Detailed {
        "  "
    } else {
        ""
    }
}
