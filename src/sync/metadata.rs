//! Syncing the `blurb`, `source` and `source_url` of Practice Exercise
//! `.meta/config.json` files from problem-specifications `metadata.toml` files.

use super::{SpecBySlug, padding, spec_slug, user_says_yes};
use crate::cli::{SyncKind, SyncOptions, show_error};
use crate::fmt::exercises::{PrettyMode, pretty_exercise_config};
use crate::log;
use crate::path::{dir_exists, file_exists, join, join_all};
use crate::types::{ExerciseConfig, ExerciseConfigKey, ExerciseKind};

#[derive(Debug, Default, PartialEq)]
pub struct UpstreamMetadata {
    pub title: String,
    pub blurb: String,
    pub source: Option<String>,
    pub source_url: Option<String>,
}

/// Parses a problem-specifications `metadata.toml` file.
pub fn parse_metadata_toml(path: &str) -> UpstreamMetadata {
    let table: toml::Table = crate::fs::read(path)
        .parse()
        .unwrap_or_else(|e: toml::de::Error| show_error(e.to_string().trim_end()));
    let get = |key| {
        table
            .get(key)
            .map(|v| v.as_str().unwrap_or_default().to_string())
    };
    UpstreamMetadata {
        title: get("title").unwrap_or_default(),
        blurb: get("blurb").unwrap_or_default(),
        source: get("source"),
        source_url: get("source_url"),
    }
}

fn is_up_to_date(e: &ExerciseConfig, m: &UpstreamMetadata) -> bool {
    e.blurb == m.blurb && e.source == m.source && e.source_url == m.source_url
}

/// Sets the `blurb`, `source` and `source_url` of `e` to those in `m`.
pub fn update(e: &mut ExerciseConfig, m: &UpstreamMetadata) {
    e.blurb = m.blurb.clone();
    e.source = m.source.clone();
    e.source_url = m.source_url.clone();
    let mut add_key = |present: bool, key| {
        if present && !e.original_key_order.contains(&key) {
            e.original_key_order.push(key);
        }
    };
    add_key(!m.blurb.is_empty(), ExerciseConfigKey::Blurb);
    add_key(m.source.is_some(), ExerciseConfigKey::Source);
    add_key(m.source_url.is_some(), ExerciseConfigKey::SourceUrl);
}

/// Prints a message for each Practice Exercise with outdated metadata, and
/// updates them if `--update` was passed and the user confirms. Returns true
/// if the metadata are synced afterwards.
pub fn check_or_update(
    opts: &SyncOptions,
    slugs: &[String],
    practice_dir: &str,
    ps_exercises_dir: &str,
    spec_by_slug: &SpecBySlug,
) -> bool {
    let mut to_write: Vec<(String, ExerciseConfig)> = Vec::new();
    let mut synced = true;
    for slug in slugs {
        let source_dir = join(ps_exercises_dir, spec_slug(spec_by_slug, slug));
        if !dir_exists(&source_dir) {
            log::detailed(format!(
                "[skip] metadata: exercise does not exist in problem-specifications: {slug}"
            ));
            continue;
        }
        let toml_path = join(&source_dir, "metadata.toml");
        let meta_dir = join_all(&[practice_dir, slug, ".meta"]);
        let config_path = join(&meta_dir, "config.json");
        if !file_exists(&toml_path) {
            log::normal(format!("[error] metadata: {slug}: missing {toml_path}"));
        } else if file_exists(&config_path) {
            let metadata = parse_metadata_toml(&toml_path);
            let mut config = ExerciseConfig::parse_file(ExerciseKind::Practice, &config_path);
            if is_up_to_date(&config, &metadata) {
                log::detailed(format!("[skip] metadata: up-to-date: {slug}"));
            } else {
                log::normal(format!("[warn] metadata: unsynced: {}{slug}", padding()));
                synced = false;
                if opts.update {
                    update(&mut config, &metadata);
                    to_write.push((config_path, config));
                }
            }
        } else {
            if dir_exists(&meta_dir) {
                log::normal(format!(
                    "[warn] metadata: missing .meta/config.json file: {slug}"
                ));
            } else {
                log::normal(format!("[warn] metadata: missing .meta directory: {slug}"));
            }
            synced = false;
            if opts.update {
                let mut config = ExerciseConfig::new(ExerciseKind::Practice);
                update(&mut config, &parse_metadata_toml(&toml_path));
                to_write.push((config_path, config));
            }
        }
    }

    if opts.update && !to_write.is_empty() && (opts.yes || user_says_yes(SyncKind::Metadata)) {
        for (path, config) in &to_write {
            crate::fs::write(path, pretty_exercise_config(config, PrettyMode::Sync));
        }
        let s = if to_write.len() > 1 { "s" } else { "" };
        log::normal(format!(
            "Updated the metadata for {} Practice Exercise{s}",
            to_write.len()
        ));
        synced = true;
    }
    synced
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metadata(
        title: &str,
        blurb: &str,
        source: Option<&str>,
        source_url: Option<&str>,
    ) -> UpstreamMetadata {
        UpstreamMetadata {
            title: title.into(),
            blurb: blurb.into(),
            source: source.map(String::from),
            source_url: source_url.map(String::from),
        }
    }

    #[test]
    fn parse() {
        let (dir, _guard) =
            crate::test_support::prob_specs("7b395a76b22bbd2d2f471dbf60eb3872e6906632");
        let parse =
            |slug: &str| parse_metadata_toml(&format!("{dir}/exercises/{slug}/metadata.toml"));
        let blurb =
            "Convert a number, represented as a sequence of digits in one base, to any other base.";
        assert_eq!(parse("all-your-base"), metadata("", blurb, None, None));
        let blurb =
            "Write a function that returns the earned points in a single toss of a Darts game.";
        let source = "Inspired by an exercise created by a professor Della Paolera in Argentina";
        assert_eq!(parse("darts"), metadata("", blurb, Some(source), None));
        let blurb = r#"Create a sentence of the form "One for X, one for me."."#;
        let url = "https://github.com/exercism/problem-specifications/issues/757";
        assert_eq!(
            parse("two-fer"),
            metadata("Two-fer", blurb, None, Some(url))
        );
        let blurb = "Calculate the number of steps to reach 1 using the Collatz conjecture.";
        let source = "An unsolved problem in mathematics named after mathematician Lothar Collatz";
        let url = "https://en.wikipedia.org/wiki/3x_%2B_1_problem";
        assert_eq!(
            parse("collatz-conjecture"),
            metadata("", blurb, Some(source), Some(url))
        );
        let blurb = "We are going to do the `Transform` step of an Extract-Transform-Load.";
        let url = "http://jumpstartlab.com";
        assert_eq!(
            parse("etl"),
            metadata("ETL", blurb, Some("The Jumpstart Lab team"), Some(url))
        );
    }

    fn config(blurb: &str, source: Option<&str>, source_url: Option<&str>) -> ExerciseConfig {
        let mut e = ExerciseConfig::new(ExerciseKind::Practice);
        e.authors = vec!["foo".into()];
        e.contributors = Some(vec!["foo".into()]);
        e.files.solution = vec!["foo".into()];
        e.files.test = vec!["foo".into()];
        e.files.example = vec!["foo".into()];
        e.blurb = blurb.into();
        e.source = source.map(String::from);
        e.source_url = source_url.map(String::from);
        e
    }

    #[test]
    fn update_sets_blurb_source_and_source_url() {
        use ExerciseConfigKey::*;
        let blurb = "This is a really good exercise.";
        let source = Some("From a conversation with ee7.");
        let m = metadata("", blurb, source, Some("https://example.com"));
        let mut e = config("", None, None);
        update(&mut e, &m);
        let mut expected = config(blurb, source, Some("https://example.com"));
        expected.original_key_order = vec![Blurb, Source, SourceUrl];
        assert_eq!(e, expected);
        assert!(is_up_to_date(&e, &m));

        // It removes a `source_url` that previously existed.
        let m = metadata("", blurb, source, None);
        let mut e = config("", source, Some("https://example.com"));
        update(&mut e, &m);
        let mut expected = config(blurb, source, None);
        expected.original_key_order = vec![Blurb, Source];
        assert_eq!(e, expected);
        assert!(is_up_to_date(&e, &m));
    }
}
