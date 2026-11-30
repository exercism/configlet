//! Syncing the `blurb`, `source` and `source_url` of Practice Exercise
//! `.meta/config.json` files from problem-specifications `metadata.toml` files.

use super::{Context, padding};
use crate::cli::SyncKind;
use crate::config::{ExerciseConfig, PracticeExerciseConfig, parse_file};
use crate::error::{Error, Result};
use crate::log;
use std::path::Path;

#[derive(Debug, Default, PartialEq)]
pub struct UpstreamMetadata {
    pub title: String,
    pub blurb: String,
    pub source: Option<String>,
    pub source_url: Option<String>,
}

impl UpstreamMetadata {
    /// Parses a problem-specifications `metadata.toml` file.
    pub fn read(path: &Path) -> Result<Self> {
        let table: toml::Table = crate::fs::read(path)?
            .parse()
            .map_err(|e: toml::de::Error| Error::Usage(e.to_string().trim_end().into()))?;
        let get = |key| {
            table
                .get(key)
                .map(|v| v.as_str().unwrap_or_default().to_string())
        };
        Ok(UpstreamMetadata {
            title: get("title").unwrap_or_default(),
            blurb: get("blurb").unwrap_or_default(),
            source: get("source"),
            source_url: get("source_url"),
        })
    }

    fn is_applied_to(&self, e: &PracticeExerciseConfig) -> bool {
        e.blurb == self.blurb && e.source == self.source && e.source_url == self.source_url
    }

    /// Sets the `blurb`, `source` and `source_url` of `e`.
    fn apply_to(&self, e: &mut PracticeExerciseConfig) {
        e.blurb = self.blurb.clone();
        e.source = self.source.clone();
        e.source_url = self.source_url.clone();
    }
}

/// Prints a message for each Practice Exercise with outdated metadata, and
/// updates them if `--update` was passed and the user confirms. Returns true
/// if the metadata are synced afterwards.
pub(super) fn check_or_update(ctx: &Context) -> Result<bool> {
    let mut to_write: Vec<(_, PracticeExerciseConfig)> = Vec::new();
    let mut synced = true;
    for slug in &ctx.slugs.practice {
        let source_dir = ctx.spec_dir(slug);
        if !source_dir.is_dir() {
            log::detailed(format!(
                "[skip] metadata: exercise does not exist in problem-specifications: {slug}"
            ));
            continue;
        }
        let toml_path = source_dir.join("metadata.toml");
        let meta_dir = ctx.practice_dir(slug).join(".meta");
        let config_path = meta_dir.join("config.json");
        if !toml_path.is_file() {
            log::normal(format!(
                "[error] metadata: {slug}: missing {}",
                toml_path.display()
            ));
            continue;
        }
        let (metadata, mut config) = if config_path.is_file() {
            let metadata = UpstreamMetadata::read(&toml_path)?;
            let config = parse_file(&config_path)?;
            if metadata.is_applied_to(&config) {
                log::detailed(format!("[skip] metadata: up-to-date: {slug}"));
                continue;
            }
            log::normal(format!("[warn] metadata: unsynced: {}{slug}", padding()));
            (Some(metadata), config)
        } else {
            if meta_dir.is_dir() {
                log::normal(format!(
                    "[warn] metadata: missing .meta/config.json file: {slug}"
                ));
            } else {
                log::normal(format!("[warn] metadata: missing .meta directory: {slug}"));
            }
            (None, PracticeExerciseConfig::default())
        };
        synced = false;
        if ctx.opts.update {
            let metadata = match metadata {
                Some(m) => m,
                None => UpstreamMetadata::read(&toml_path)?,
            };
            metadata.apply_to(&mut config);
            to_write.push((config_path, config));
        }
    }

    if !to_write.is_empty() && ctx.should_update(SyncKind::Metadata)? {
        let n = to_write.len();
        for (path, config) in to_write {
            crate::fs::write(&path, ExerciseConfig::Practice(config).to_pretty_json())?;
        }
        let s = if n > 1 { "s" } else { "" };
        log::normal(format!("Updated the metadata for {n} Practice Exercise{s}"));
        synced = true;
    }
    Ok(synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PracticeExerciseFiles;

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
        let parse = |slug: &str| {
            let path = format!("{dir}/exercises/{slug}/metadata.toml");
            UpstreamMetadata::read(Path::new(&path)).unwrap()
        };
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

    fn config(
        blurb: &str,
        source: Option<&str>,
        source_url: Option<&str>,
    ) -> PracticeExerciseConfig {
        PracticeExerciseConfig {
            authors: vec!["foo".into()],
            contributors: Some(vec!["foo".into()]),
            files: PracticeExerciseFiles {
                solution: vec!["foo".into()],
                test: vec!["foo".into()],
                example: vec!["foo".into()],
                ..Default::default()
            },
            blurb: blurb.into(),
            source: source.map(String::from),
            source_url: source_url.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn update_sets_blurb_source_and_source_url() {
        let blurb = "This is a really good exercise.";
        let source = Some("From a conversation with ee7.");
        let m = metadata("", blurb, source, Some("https://example.com"));
        let mut e = config("", None, None);
        m.apply_to(&mut e);
        assert_eq!(e, config(blurb, source, Some("https://example.com")));
        assert!(m.is_applied_to(&e));

        // It removes a `source_url` that previously existed.
        let m = metadata("", blurb, source, None);
        let mut e = config("", source, Some("https://example.com"));
        m.apply_to(&mut e);
        assert_eq!(e, config(blurb, source, None));
        assert!(m.is_applied_to(&e));
    }
}
