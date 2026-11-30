//! Checks of the `.approaches` and `.articles` directories of exercises.

use super::checks::Format::{Kebab, Uuid};
use super::checks::{Check, JSON_ROOT};
use super::{FileLinter, Linter};
use crate::config::{DocumentKind, ExerciseKind};
use crate::error::{Error, Result};
use crate::fs::sorted_subdirs;
use serde_json::Value;
use std::path::Path;

/// Returns true if the file at `path` exists and is not empty. Otherwise
/// prints `msg_missing` or an error about the empty file.
fn check_file_not_missing_or_empty(l: &mut Linter, path: &Path, msg_missing: &str) -> bool {
    if !path.is_file() {
        l.fail_at(path.display(), msg_missing, "")
    } else if std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        l.fail_at(path.display(), "The below file is empty", "")
    } else {
        true
    }
}

fn has_valid_introduction(f: &mut FileLinter, data: &Value) -> Result {
    const K: &str = "introduction";
    if f.has_object(data, K, false) {
        // The Nim implementation exits with this error for a missing key.
        let intro = data
            .get(K)
            .ok_or_else(|| Error::Usage("key not found: introduction".into()))?;
        f.has_strings(intro, "authors", K, Check::required().unique());
        f.has_strings(intro, "contributors", K, Check::optional());
    }
    if data.get(K).is_some() {
        let path = parent(f.path).join("introduction.md");
        let msg = format!(
            "The config.json '{K}' object is present, but there is no corresponding introduction file at the below location"
        );
        check_file_not_missing_or_empty(f.linter, &path, &msg);
    }
    Ok(())
}

fn parent(path: &Path) -> &Path {
    path.parent().unwrap_or(Path::new(""))
}

fn is_valid_approach_or_article(
    f: &mut FileLinter,
    data: &Value,
    context: &str,
    kind: DocumentKind,
) -> bool {
    if !f.is_object(data, context) {
        return false;
    }
    let checks = [
        f.has_string(data, "uuid", context, Check::required().format(Uuid)),
        f.has_string(data, "slug", context, Check::required().format(Kebab)),
        f.has_string(data, "title", context, Check::required().max_len(255)),
        f.has_string(data, "blurb", context, Check::required().max_len(280)),
        f.has_strings(data, "authors", context, Check::required().unique()),
        f.has_strings(data, "contributors", context, Check::optional()),
        kind == DocumentKind::Articles || f.has_valid_analyzer_tags(data),
    ];
    if !checks.iter().all(|&ok| ok) {
        return false;
    }
    let slug = data["slug"].as_str().unwrap_or_default();
    let slug_dir = parent(f.path).join(slug);
    let start =
        format!("A config.json '{context}.slug' value is '{slug}', but there is no corresponding");
    let l = &mut *f.linter;
    let dir_msg = format!("{start} directory at the below location");
    let mut ok = slug_dir.is_dir() || l.fail_at(slug_dir.display(), &dir_msg, "");
    let content_msg = format!("{start} content file at the below location");
    ok &= check_file_not_missing_or_empty(l, &slug_dir.join("content.md"), &content_msg);
    let snippet_msg = format!("{start} snippet file at the below location");
    ok &= check_file_not_missing_or_empty(l, &slug_dir.join(kind.snippet()), &snippet_msg);
    ok
}

fn check_config(f: &mut FileLinter, data: &Value, kind: DocumentKind) -> Result {
    if !f.is_object(data, JSON_ROOT) {
        return Ok(());
    }
    let errors = f.linter.errors;
    if kind == DocumentKind::Approaches {
        has_valid_introduction(f, data)?;
    }
    let key = kind.key();
    f.has_array(data, key, "", Check::optional(), |f, item, context| {
        is_valid_approach_or_article(f, item, context, kind)
    });
    if f.linter.errors > errors {
        return Ok(());
    }
    let slugs: Vec<&str> = data[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["slug"].as_str())
        .collect();
    for dir in sorted_subdirs(parent(f.path)) {
        if !slugs.contains(&dir.as_str()) {
            f.fail(&format!(
                "There is no '{key}.slug' key with the value '{dir}', but a sibling directory exists with that name"
            ));
        }
    }
    Ok(())
}

fn check_config_if_present(l: &mut Linter, exercise_dir: &Path, kind: DocumentKind) -> Result {
    let dir = exercise_dir.join(kind.dir());
    let path = dir.join("config.json");
    if path.is_file() {
        if let Some(data) = l.parse_json_file(&path, false)? {
            check_config(&mut l.file(&path), &data, kind)?;
        }
        return Ok(());
    }
    if kind == DocumentKind::Approaches && dir.join("introduction.md").is_file() {
        l.fail_at(
            dir.display(),
            "The below directory has an 'introduction.md' file, but does not contain a 'config.json' file",
            "",
        );
    }
    for subdir in sorted_subdirs(&dir) {
        let msg = format!(
            "The below directory has a '{subdir}' subdirectory, but does not contain a 'config.json' file"
        );
        l.fail_at(dir.display(), &msg, "");
    }
    Ok(())
}

/// Returns the number of lines in `s`, including a final line without a
/// newline. For articles, lines that open or close a code fence are excluded.
pub fn count_lines_without_code_fence(s: &str, kind: DocumentKind) -> usize {
    if s.is_empty() {
        return 0;
    }
    let mut count = split_lines(s)
        .iter()
        .filter(|line| !(line.starts_with("```") && kind == DocumentKind::Articles))
        .count();
    if s.ends_with('\n') {
        count = count.saturating_sub(1);
    }
    count
}

/// Splits `s` into lines at "\r\n", "\r" or "\n". A final line ending gives
/// a final empty line.
fn split_lines(s: &str) -> Vec<&str> {
    let mut lines = vec![];
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\r' || b[i] == b'\n' {
            lines.push(&s[start..i]);
            if b[i] == b'\r' && b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    lines.push(&s[start..]);
    lines
}

fn check_snippets(l: &mut Linter, exercise_dir: &Path, kind: DocumentKind) {
    let dir = exercise_dir.join(kind.dir());
    for subdir in sorted_subdirs(&dir) {
        let path = dir.join(&subdir).join(kind.snippet());
        if let Ok(contents) = std::fs::read_to_string(&path) {
            let n = count_lines_without_code_fence(&contents, kind);
            if n > 8 {
                let msg =
                    format!("The file is {n} lines long, but it must be at most 8 lines long");
                l.fail_at(path.display(), &msg, "");
            }
        }
    }
}

pub fn check(l: &mut Linter, track_dir: &Path) -> Result {
    for kind in [ExerciseKind::Concept, ExerciseKind::Practice] {
        let exercises_dir = track_dir.join("exercises").join(kind.as_str());
        for slug in sorted_subdirs(&exercises_dir) {
            let exercise_dir = exercises_dir.join(&slug);
            for dk in [DocumentKind::Approaches, DocumentKind::Articles] {
                check_config_if_present(l, &exercise_dir, dk)?;
                check_snippets(l, &exercise_dir, dk);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use DocumentKind::*;

    #[test]
    fn without_code_fence() {
        for (s, n) in [
            ("", 0),
            ("a", 1),
            ("a\n", 1),
            ("foo\n", 1),
            ("foo\nb", 2),
            ("foo\nbar", 2),
            ("foo\nbar\n", 2),
            ("foo\nbar\nfoo", 3),
        ] {
            assert_eq!(count_lines_without_code_fence(s, Articles), n, "{s:?}");
        }
    }

    #[test]
    fn with_code_fence() {
        let only = "```nim\necho \"foo\"\n```";
        assert_eq!(count_lines_without_code_fence(only, Articles), 1);
        assert_eq!(count_lines_without_code_fence(only, Approaches), 3);
        let start = "```nim\necho \"foo\"\n```\n\nSome content.\n";
        assert_eq!(count_lines_without_code_fence(start, Articles), 3);
        assert_eq!(count_lines_without_code_fence(start, Approaches), 5);
        let end = "# Some header\n\nSome content.\n\n```nim\necho \"foo\"\n```\n";
        assert_eq!(count_lines_without_code_fence(end, Articles), 5);
        assert_eq!(count_lines_without_code_fence(end, Approaches), 7);
        let middle =
            "# Some header\n\nSome content.\n\n```nim\necho \"foo\"\n```\n\nSome content.\n";
        assert_eq!(count_lines_without_code_fence(middle, Articles), 7);
        assert_eq!(count_lines_without_code_fence(middle, Approaches), 9);
    }
}
