//! `configlet info`: print some information about the track.

use crate::config::{Status, TrackConfig};
use crate::error::{Error, Result};
use crate::log::{BLUE, COLOR_STDOUT, colored};
use crate::probspecs::ProbSpecsDir;
use std::collections::BTreeSet;
use std::path::Path;

fn header(s: &str) -> String {
    format!("{}\n", colored(s, BLUE, *COLOR_STDOUT))
}

fn lines(set: &BTreeSet<&str>) -> String {
    set.iter().map(|s| format!("{s}\n")).collect()
}

/// Returns a header, and then the items of `set` in alphabetical order.
fn show(set: BTreeSet<&str>, title: &str) -> String {
    let items = if set.is_empty() {
        "none\n".into()
    } else {
        lines(&set)
    };
    format!("{}{items}\n", header(title))
}

fn concepts_info(t: &TrackConfig) -> String {
    let concepts: BTreeSet<&str> = t.concepts.iter().map(|c| c.slug.as_str()).collect();
    let practice = &t.exercises.practice;
    let prereqs: BTreeSet<&str> = practice
        .iter()
        .flat_map(|p| &p.prerequisites)
        .map(String::as_str)
        .collect();
    let practices: BTreeSet<&str> = practice
        .iter()
        .flat_map(|p| &p.practices)
        .map(String::as_str)
        .collect();
    let mut result = show(
        concepts.difference(&prereqs).copied().collect(),
        "Concepts that aren't a prerequisite for any Practice Exercise:",
    );
    result += &show(
        concepts.difference(&practices).copied().collect(),
        "Concepts that aren't practiced by any Practice Exercise:",
    );
    result += &show(
        prereqs.difference(&practices).copied().collect(),
        "Concepts that are a prerequisite, but aren't practiced by any Practice Exercise:",
    );
    result.pop();
    result
}

fn unimplemented_exercises(t: &TrackConfig, prob_specs_dir: &ProbSpecsDir) -> String {
    let dir = prob_specs_dir.exercises_dir();
    let mut with_data = BTreeSet::new();
    let mut without_data = BTreeSet::new();
    let implemented: BTreeSet<&str> = t
        .exercises
        .practice
        .iter()
        .map(|p| p.slug.as_str())
        .chain(t.exercises.foregone.iter().map(String::as_str))
        .collect();
    let slugs = crate::fs::sorted_subdirs(&dir);
    for slug in &slugs {
        let exercise_dir = dir.join(slug);
        if exercise_dir.join(".deprecated").is_file() || implemented.contains(slug.as_str()) {
            continue;
        }
        if exercise_dir.join("canonical-data.json").is_file() {
            with_data.insert(slug.as_str());
        } else {
            without_data.insert(slug.as_str());
        }
    }
    let mut result = header(&format!(
        "There are {} non-deprecated exercises in `exercism/problem-specifications` that\n\
         are both unimplemented and not in the track config `exercises.foregone` array:",
        with_data.len() + without_data.len()
    ));
    if with_data.is_empty() && without_data.is_empty() {
        result.push_str("none\n");
    }
    for (set, s) in [(with_data, "With"), (without_data, "Without")] {
        if !set.is_empty() {
            result.push_str(&format!("\n{s} canonical data:\n{}", lines(&set)));
        }
    }
    result
}

fn track_summary(t: &TrackConfig) -> String {
    let count = |statuses: Vec<Status>| -> (usize, usize) {
        let visible = statuses.iter().filter(|s| s.is_visible()).count();
        let wip = statuses.iter().filter(|&&s| s == Status::Wip).count();
        (visible, wip)
    };
    let (concept, concept_wip) = count(t.exercises.concept.iter().map(|e| e.status).collect());
    let (practice, practice_wip) = count(t.exercises.practice.iter().map(|e| e.status).collect());
    format!(
        "{}{concept:>3} Concept Exercises (plus {concept_wip} work-in-progress)\n\
         {practice:>3} Practice Exercises (plus {practice_wip} work-in-progress)\n\
         {:>3} Exercises in total (plus {} work-in-progress)\n\
         {:>3} Concepts",
        header("Track summary:"),
        concept + practice,
        concept_wip + practice_wip,
        t.concepts.len()
    )
}

/// Prints information about the track. `is_current_dir` says whether the
/// track directory is the current directory, which gives a hint if the
/// track has no `config.json` file.
pub fn info(track_dir: &Path, is_current_dir: bool, offline: bool) -> Result {
    let path = track_dir.join("config.json");
    if !path.is_file() {
        let mut msg = format!("file does not exist: {}", path.display());
        if is_current_dir {
            msg.push_str(
                "\nBy default, configlet looks for the track config.json file in the current directory.\n\
                 To specify a different directory, use this option: --track-dir <dir>",
            );
        }
        return Err(Error::Usage(msg));
    }
    let t = TrackConfig::from_contents(&crate::fs::read(&path)?)?;
    let prob_specs_dir = ProbSpecsDir::new(offline)?;
    println!("{}", concepts_info(&t));
    println!("{}", unimplemented_exercises(&t, &prob_specs_dir));
    println!("{}", track_summary(&t));
    Ok(())
}
