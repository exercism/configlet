//! Checks of the `.approaches` and `.articles` directories of exercises.

use super::checks::Format::{Kebab, Uuid};
use super::checks::{Check, JSON_ROOT};
use super::{FileLinter, Linter};
use crate::config::ExerciseKind;
use crate::fs::sorted_subdirs;
use crate::path::{dir_exists, file_exists, join, join_all, parent};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub enum DocumentKind {
    Approaches,
    Articles,
}

impl DocumentKind {
    /// The key of the array in the `config.json` file.
    fn key(self) -> &'static str {
        match self {
            DocumentKind::Approaches => "approaches",
            DocumentKind::Articles => "articles",
        }
    }

    fn dir(self) -> &'static str {
        match self {
            DocumentKind::Approaches => ".approaches",
            DocumentKind::Articles => ".articles",
        }
    }

    fn snippet(self) -> &'static str {
        match self {
            DocumentKind::Approaches => "snippet.txt",
            DocumentKind::Articles => "snippet.md",
        }
    }
}

/// Returns true if the file at `path` exists and is not empty. Otherwise
/// prints `msg_missing` or an error about the empty file.
fn check_file_not_missing_or_empty(l: &mut Linter, path: &str, msg_missing: &str) -> bool {
    if !file_exists(path) {
        l.fail_at(path, msg_missing, "")
    } else if std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        l.fail_at(path, "The below file is empty", "")
    } else {
        true
    }
}

fn has_valid_introduction(f: &mut FileLinter, data: &Value) {
    const K: &str = "introduction";
    if f.has_object(data, K, false) {
        // The Nim implementation exits with this error for a missing key.
        let intro = data
            .get(K)
            .unwrap_or_else(|| crate::cli::show_error("key not found: introduction"));
        f.has_strings(intro, "authors", K, Check::required().unique());
        f.has_strings(intro, "contributors", K, Check::optional());
    }
    if data.get(K).is_some() {
        let path = join(parent(f.path), "introduction.md");
        let msg = format!(
            "The config.json '{K}' object is present, but there is no corresponding introduction file at the below location"
        );
        check_file_not_missing_or_empty(f.linter, &path, &msg);
    }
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
    let dir = parent(f.path);
    let slug_dir = join(&dir, slug);
    let start =
        format!("A config.json '{context}.slug' value is '{slug}', but there is no corresponding");
    let l = &mut *f.linter;
    let mut ok = dir_exists(&slug_dir)
        || l.fail_at(
            &slug_dir,
            &format!("{start} directory at the below location"),
            "",
        );
    let content_msg = format!("{start} content file at the below location");
    ok &= check_file_not_missing_or_empty(l, &join(&slug_dir, "content.md"), &content_msg);
    let snippet_msg = format!("{start} snippet file at the below location");
    ok &= check_file_not_missing_or_empty(l, &join(&slug_dir, kind.snippet()), &snippet_msg);
    ok
}

fn check_config(f: &mut FileLinter, data: &Value, kind: DocumentKind) {
    if !f.is_object(data, JSON_ROOT) {
        return;
    }
    let errors = f.linter.errors;
    if kind == DocumentKind::Approaches {
        has_valid_introduction(f, data);
    }
    let key = kind.key();
    f.has_array(data, key, "", Check::optional(), |f, item, context| {
        is_valid_approach_or_article(f, item, context, kind)
    });
    if f.linter.errors > errors {
        return;
    }
    let slugs: Vec<&str> = data[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["slug"].as_str())
        .collect();
    for dir in sorted_subdirs(&parent(f.path)) {
        if !slugs.contains(&dir.as_str()) {
            f.fail(&format!(
                "There is no '{key}.slug' key with the value '{dir}', but a sibling directory exists with that name"
            ));
        }
    }
}

fn check_config_if_present(l: &mut Linter, exercise_dir: &str, kind: DocumentKind) {
    let dir = join(exercise_dir, kind.dir());
    let path = join(&dir, "config.json");
    if file_exists(&path) {
        if let Some(data) = l.parse_json_file(&path, false) {
            check_config(&mut l.file(&path), &data, kind);
        }
        return;
    }
    if kind == DocumentKind::Approaches && file_exists(&join(&dir, "introduction.md")) {
        l.fail_at(
            &dir,
            "The below directory has an 'introduction.md' file, but does not contain a 'config.json' file",
            "",
        );
    }
    for subdir in sorted_subdirs(&dir) {
        let msg = format!(
            "The below directory has a '{subdir}' subdirectory, but does not contain a 'config.json' file"
        );
        l.fail_at(&dir, &msg, "");
    }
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

fn check_snippets(l: &mut Linter, exercise_dir: &str, kind: DocumentKind) {
    let dir = join(exercise_dir, kind.dir());
    for subdir in sorted_subdirs(&dir) {
        let path = join_all(&[&dir, &subdir, kind.snippet()]);
        if let Ok(contents) = std::fs::read_to_string(&path) {
            let n = count_lines_without_code_fence(&contents, kind);
            if n > 8 {
                let msg =
                    format!("The file is {n} lines long, but it must be at most 8 lines long");
                l.fail_at(&path, &msg, "");
            }
        }
    }
}

pub fn check(l: &mut Linter, track_dir: &str) {
    for kind in [ExerciseKind::Concept, ExerciseKind::Practice] {
        let exercises_dir = join_all(&[track_dir, "exercises", kind.as_str()]);
        for slug in sorted_subdirs(&exercises_dir) {
            let exercise_dir = join(&exercises_dir, &slug);
            for dk in [DocumentKind::Approaches, DocumentKind::Articles] {
                check_config_if_present(l, &exercise_dir, dk);
                check_snippets(l, &exercise_dir, dk);
            }
        }
    }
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
