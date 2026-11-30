//! Checks of the `.approaches` and `.articles` directories of exercises.

use super::validators::*;
use crate::fs::sorted_subdirs;
use crate::path::{dir_exists, file_exists, join, join_all, parent};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub enum DocumentKind {
    Approaches,
    Articles,
}

impl DocumentKind {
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

fn check_file_not_missing_or_empty(path: &str, msg_missing: &str) -> bool {
    if !file_exists(path) {
        print_error(msg_missing, path, "");
        false
    } else if std::fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        print_error("The below file is empty", path, "");
        false
    } else {
        true
    }
}

fn has_valid_introduction(data: &Value, path: &str) -> bool {
    const K: &str = "introduction";
    let mut ok = false;
    if has_object(data, K, path, "", false) {
        // The Nim implementation exits with this error for a missing key.
        let d = data
            .get(K)
            .unwrap_or_else(|| crate::cli::show_error("key not found: introduction"));
        let checks = [
            has_array_of_strings(
                d,
                "authors",
                path,
                K,
                Check {
                    unique: true,
                    ..Check::default()
                },
            ),
            has_array_of_strings(
                d,
                "contributors",
                path,
                K,
                Check {
                    required: false,
                    ..Check::default()
                },
            ),
        ];
        ok = checks.iter().all(|&ok| ok);
    }
    if data.get(K).is_some() {
        let intro_path = join(parent(path), "introduction.md");
        let msg = format!(
            "The config.json '{K}' object is present, but there is no corresponding introduction file at the below location"
        );
        if !check_file_not_missing_or_empty(&intro_path, &msg) {
            ok = false;
        }
    }
    ok
}

fn is_valid_approach_or_article(
    data: &Value,
    context: &str,
    path: &str,
    kind: DocumentKind,
) -> bool {
    if !is_object(data, context, path, "", "") {
        return false;
    }
    let optional = Check {
        required: false,
        ..Check::default()
    };
    let checks = [
        has_string(
            data,
            "uuid",
            path,
            context,
            Check {
                uuid: true,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "slug",
            path,
            context,
            Check {
                kebab: true,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "title",
            path,
            context,
            Check {
                max_len: 255,
                ..Check::default()
            },
        ),
        has_string(
            data,
            "blurb",
            path,
            context,
            Check {
                max_len: 280,
                ..Check::default()
            },
        ),
        has_array_of_strings(
            data,
            "authors",
            path,
            context,
            Check {
                unique: true,
                ..Check::default()
            },
        ),
        has_array_of_strings(data, "contributors", path, context, optional),
        kind == DocumentKind::Articles || has_valid_analyzer_tags(data, path),
    ];
    if !checks.iter().all(|&ok| ok) {
        return false;
    }
    let slug = data.get("slug").and_then(Value::as_str).unwrap_or_default();
    let dir = parent(path);
    let slug_dir = join(&dir, slug);
    let start =
        format!("A config.json '{context}.slug' value is '{slug}', but there is no corresponding");
    let mut ok = true;
    if !dir_exists(&slug_dir) {
        print_error(
            &format!("{start} directory at the below location"),
            &slug_dir,
            "",
        );
        ok = false;
    }
    let content_msg = format!("{start} content file at the below location");
    ok &= check_file_not_missing_or_empty(&join(&slug_dir, "content.md"), &content_msg);
    let snippet_msg = format!("{start} snippet file at the below location");
    let snippet = if dir.ends_with(DocumentKind::Approaches.dir()) {
        "snippet.txt"
    } else {
        "snippet.md"
    };
    ok &= check_file_not_missing_or_empty(&join(&slug_dir, snippet), &snippet_msg);
    ok
}

fn is_valid_approach(data: &Value, context: &str, path: &str) -> bool {
    is_valid_approach_or_article(data, context, path, DocumentKind::Approaches)
}

fn is_valid_article(data: &Value, context: &str, path: &str) -> bool {
    is_valid_approach_or_article(data, context, path, DocumentKind::Articles)
}

fn is_valid_config(data: &Value, path: &str, kind: DocumentKind) -> bool {
    if !is_object(data, JSON_ROOT, path, "", "") {
        return false;
    }
    let key = &kind.dir()[1..];
    let item_check = if kind == DocumentKind::Approaches {
        is_valid_approach
    } else {
        is_valid_article
    };
    let checks = [
        kind == DocumentKind::Articles || has_valid_introduction(data, path),
        has_array_of(data, key, path, item_check, "", false, (1, usize::MAX), ""),
    ];
    if !checks.iter().all(|&ok| ok) {
        return false;
    }
    let slugs: Vec<&str> = data
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| match e.get("slug") {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        })
        .collect();
    let mut ok = true;
    for dir in sorted_subdirs(&parent(path)) {
        if !slugs.contains(&dir.as_str()) {
            let msg = format!(
                "There is no '{key}.slug' key with the value '{dir}', but a sibling directory exists with that name"
            );
            print_error(&msg, path, "");
            ok = false;
        }
    }
    ok
}

fn is_config_missing_or_valid(exercise_dir: &str, kind: DocumentKind) -> bool {
    let dir = join(exercise_dir, kind.dir());
    let path = join(&dir, "config.json");
    if file_exists(&path) {
        return parse_json_file(&path, false)
            .is_some_and(|data| is_valid_config(&data, &path, kind));
    }
    let mut ok = true;
    if kind == DocumentKind::Approaches && file_exists(&join(&dir, "introduction.md")) {
        print_error(
            "The below directory has an 'introduction.md' file, but does not contain a 'config.json' file",
            &dir,
            "",
        );
        ok = false;
    }
    for subdir in sorted_subdirs(&dir) {
        let msg = format!(
            "The below directory has a '{subdir}' subdirectory, but does not contain a 'config.json' file"
        );
        print_error(&msg, &dir, "");
        ok = false;
    }
    ok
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

fn is_every_snippet_valid(exercise_dir: &str, kind: DocumentKind) -> bool {
    let dir = join(exercise_dir, kind.dir());
    let mut ok = true;
    for subdir in sorted_subdirs(&dir) {
        let path = join_all(&[&dir, &subdir, kind.snippet()]);
        if let Ok(contents) = std::fs::read_to_string(&path) {
            let n = count_lines_without_code_fence(&contents, kind);
            if n > 8 {
                print_error(
                    &format!("The file is {n} lines long, but it must be at most 8 lines long"),
                    &path,
                    "",
                );
                ok = false;
            }
        }
    }
    ok
}

pub fn is_every_approach_and_article_valid(track_dir: &str) -> bool {
    let mut ok = true;
    for kind in ["concept", "practice"] {
        let exercises_dir = join_all(&[track_dir, "exercises", kind]);
        for slug in sorted_subdirs(&exercises_dir) {
            let exercise_dir = join(&exercises_dir, &slug);
            for dk in [DocumentKind::Approaches, DocumentKind::Articles] {
                ok &= is_config_missing_or_valid(&exercise_dir, dk);
                ok &= is_every_snippet_valid(&exercise_dir, dk);
            }
        }
    }
    ok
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
