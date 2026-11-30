//! `configlet lint`: check the track configuration for correctness.

mod approaches_and_articles;
mod exercises;
mod track_config;
pub mod validators;

use crate::log;
use std::sync::atomic::Ordering;

pub fn lint(track_dir: &str) {
    println!(
        "The lint command is under development.
To check your track using the latest linting rules,
please regularly update configlet and re-run this command.
"
    );
    // Run every check, even after one fails, to show every problem.
    let checks = [
        track_config::is_track_config_valid(track_dir),
        exercises::exercise_docs_exist(track_dir, "concept"),
        exercises::exercise_docs_exist(track_dir, "practice"),
        exercises::concept_docs_exist(track_dir),
        exercises::is_every_concept_links_file_valid(track_dir),
        exercises::is_every_concept_config_valid(track_dir),
        exercises::is_every_exercise_config_valid(track_dir, "concept"),
        exercises::is_every_exercise_config_valid(track_dir, "practice"),
        approaches_and_articles::is_every_approach_and_article_valid(track_dir),
        exercises::shared_exercise_docs_exist(track_dir),
        exercises::track_docs_exist(track_dir),
    ];
    const URL: &str = "https://exercism.org/docs/building/configlet/lint";
    if !checks.iter().all(|&ok| ok) {
        println!(
            "Configlet detected at least one problem.
For more information on resolving the problems, please see the documentation:
{URL}"
        );
        std::process::exit(1);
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
    if log::PRINTED_WARNING.load(Ordering::Relaxed) {
        println!();
        log::warn(
            "Configlet produced at least one warning.
These warnings might become errors in a future configlet release.
For more information, please see the documentation:",
            URL,
            false,
        );
    }
}
