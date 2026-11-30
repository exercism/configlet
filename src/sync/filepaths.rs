//! Populating empty `files` values in exercise `.meta/config.json` files from
//! the patterns in the track `config.json` file.

use super::{Context, padding};
use crate::cli::SyncKind;
use crate::config::{ExerciseConfig, FilePatterns};
use crate::error::Result;
use crate::log;

/// Returns the words of the kebab-case `slug` joined by `separator`, each
/// starting with an uppercase letter. If `capitalize_first` is false, the
/// first word is left as it is.
pub fn join_words(slug: &str, separator: &str, capitalize_first: bool) -> String {
    let words: Vec<String> = slug
        .split('-')
        .enumerate()
        .map(|(i, word)| {
            let mut chars = word.chars();
            match chars.next() {
                Some(c) if i > 0 || capitalize_first => {
                    c.to_ascii_uppercase().to_string() + chars.as_str()
                }
                _ => word.to_string(),
            }
        })
        .collect();
    words.join(separator)
}

/// Returns `patterns` with the placeholders replaced by forms of `slug`.
pub fn to_filepaths(patterns: &[String], slug: &str) -> Vec<String> {
    patterns
        .iter()
        .map(|p| {
            p.replace("%{snake_slug}", &slug.replace('-', "_"))
                .replace("%{kebab_slug}", slug)
                .replace("%{camel_slug}", &join_words(slug, "", false))
                .replace("%{pascal_slug}", &join_words(slug, "", true))
        })
        .collect()
}

fn is_empty(files: &[String]) -> bool {
    files.is_empty() || files == [""]
}

/// Pairs each `files` value of an exercise with its pattern in the track config.
fn fields<'a>(
    e: &'a mut ExerciseConfig,
    p: &'a FilePatterns,
) -> [(&'a mut Vec<String>, &'a Vec<String>); 5] {
    match e {
        ExerciseConfig::Concept(c) => {
            let f = &mut c.files;
            [
                (&mut f.solution, &p.solution),
                (&mut f.test, &p.test),
                (&mut f.exemplar, &p.exemplar),
                (&mut f.editor, &p.editor),
                (&mut f.invalidator, &p.invalidator),
            ]
        }
        ExerciseConfig::Practice(c) => {
            let f = &mut c.files;
            [
                (&mut f.solution, &p.solution),
                (&mut f.test, &p.test),
                (&mut f.example, &p.example),
                (&mut f.editor, &p.editor),
                (&mut f.invalidator, &p.invalidator),
            ]
        }
    }
}

/// Returns true if every `files` value of `e` is either non-empty or has no
/// pattern in the track config.
fn has_synced_filepaths(e: &mut ExerciseConfig, patterns: &FilePatterns) -> bool {
    fields(e, patterns)
        .iter()
        .all(|(f, p)| p.is_empty() || !is_empty(f))
}

/// Sets each empty `files` value of `e` from its pattern in the track config.
pub fn update(e: &mut ExerciseConfig, patterns: &FilePatterns, slug: &str) {
    for (f, p) in fields(e, patterns) {
        if is_empty(f) && !p.is_empty() {
            *f = to_filepaths(p, slug);
        }
    }
}

/// Prints a message for each exercise that lacks a `.meta/config.json` file,
/// or has an empty `files` value that has a pattern in the track config.
/// Populates those values if `--update` was passed and the user confirms.
/// Returns true if the filepaths are synced afterwards.
pub(super) fn check_or_update(ctx: &Context) -> Result<bool> {
    let patterns = &ctx.patterns;
    let mut to_write = Vec::new();
    let mut synced = true;
    for (kind, slug) in ctx.slugs.iter() {
        let meta_dir = ctx.exercise_dir(kind, slug).join(".meta");
        let path = meta_dir.join("config.json");
        if path.is_file() {
            let mut config = ExerciseConfig::parse_file(kind, &path)?;
            if has_synced_filepaths(&mut config, patterns) {
                log::detailed!("[skip] filepaths: up-to-date: {slug}");
                continue;
            }
            log::normal!("[warn] filepaths: unsynced: {}{slug}", padding());
            synced = false;
            update(&mut config, patterns, slug);
            to_write.push((path, config));
        } else {
            if meta_dir.is_dir() {
                log::normal!("[warn] filepaths: missing .meta/config.json: {slug}");
            } else {
                log::normal!("[warn] filepaths: missing .meta directory: {slug}");
            }
            synced = false;
            if ctx.opts.update {
                let mut config = ExerciseConfig::new(kind);
                update(&mut config, patterns, slug);
                to_write.push((path, config));
            }
        }
    }

    if !to_write.is_empty() && ctx.should_update(SyncKind::Filepaths)? {
        for (path, config) in &to_write {
            crate::fs::write(path, config.to_pretty_json())?;
        }
        let s = if to_write.len() > 1 { "s" } else { "" };
        log::normal!("Updated the filepaths for {} exercise{s}", to_write.len());
        synced = true;
    }
    Ok(synced)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ExerciseKind;
    use crate::config::{
        ConceptExerciseConfig, ConceptExerciseFiles, PracticeExerciseConfig, PracticeExerciseFiles,
    };

    fn strings(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn patterns() -> FilePatterns {
        FilePatterns {
            solution: strings(&["prefix/%{snake_slug}.foo"]),
            test: strings(&["%{kebab_slug}_test.foo"]),
            exemplar: strings(&[".meta/%{camel_slug}.foo"]),
            example: strings(&[".meta/%{pascal_slug}.foo"]),
            editor: strings(&["%{pascal_slug}.bar", "%{snake_slug}.baz"]),
            invalidator: strings(&["%{camel_slug}.qux"]),
        }
    }

    #[test]
    fn synced_exercises_are_unchanged() {
        let concept = ExerciseConfig::Concept(ConceptExerciseConfig {
            files: ConceptExerciseFiles {
                solution: strings(&["a"]),
                test: strings(&["b"]),
                exemplar: strings(&["c"]),
                editor: strings(&["d"]),
                invalidator: strings(&["e"]),
            },
            ..Default::default()
        });
        let practice = ExerciseConfig::Practice(PracticeExerciseConfig {
            files: PracticeExerciseFiles {
                solution: strings(&["a"]),
                test: strings(&["b"]),
                example: strings(&["c"]),
                editor: strings(&["d"]),
                invalidator: strings(&["e"]),
            },
            ..Default::default()
        });
        for expected in [concept, practice] {
            let mut config = expected.clone();
            update(&mut config, &patterns(), "my-exercise");
            assert_eq!(config, expected);
        }
    }

    #[test]
    fn every_placeholder() {
        let mut config = ExerciseConfig::new(ExerciseKind::Concept);
        update(&mut config, &patterns(), "my-exercise");
        let expected = ConceptExerciseFiles {
            solution: strings(&["prefix/my_exercise.foo"]),
            test: strings(&["my-exercise_test.foo"]),
            exemplar: strings(&[".meta/myExercise.foo"]),
            editor: strings(&["MyExercise.bar", "my_exercise.baz"]),
            invalidator: strings(&["myExercise.qux"]),
        };
        assert_eq!(
            config,
            ExerciseConfig::Concept(ConceptExerciseConfig {
                files: expected,
                ..Default::default()
            })
        );

        let mut config = ExerciseConfig::new(ExerciseKind::Practice);
        update(&mut config, &patterns(), "my-exercise");
        let ExerciseConfig::Practice(config) = config else {
            panic!("expected a Practice Exercise config")
        };
        assert_eq!(config.files.example, strings(&[".meta/MyExercise.foo"]));
    }
}
