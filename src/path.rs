//! Joining paths in the same way as Nim's `joinPath`, which removes `.`
//! components, resolves `..` components, and collapses repeated separators.
//! configlet prints many joined paths, so this keeps its output the same as
//! the Nim implementation.

use std::path::Path;

const DIR_SEP: char = std::path::MAIN_SEPARATOR;

fn is_sep(c: u8) -> bool {
    c == b'/' || (cfg!(windows) && c == b'\\')
}

/// Ensures `path` has exactly 0 or 1 trailing separator, compressing any
/// trailing `/.`.
fn normalize_path_end(path: &mut String, trailing_sep: bool) {
    if path.is_empty() {
        return;
    }
    let b = path.as_bytes();
    let mut i = b.len();
    while i >= 1 {
        if is_sep(b[i - 1]) || (b[i - 1] == b'.' && i >= 2 && is_sep(b[i - 2])) {
            i -= 1;
        } else {
            break;
        }
    }
    if trailing_sep {
        path.truncate(i);
        path.push(DIR_SEP);
    } else if i > 0 {
        path.truncate(i);
    } else {
        *path = DIR_SEP.to_string();
    }
}

/// Returns the components of `x` as byte ranges. A leading separator is a
/// component of its own.
fn components(x: &str, not_first: bool) -> Vec<(usize, usize)> {
    let b = x.as_bytes();
    let mut result = vec![];
    let mut i = 0;
    let mut not_first = not_first;
    if not_first {
        while i < b.len() && is_sep(b[i]) {
            i += 1;
        }
    }
    while i < b.len() {
        let start = i;
        if !not_first && is_sep(b[i]) {
            i += 1;
        } else {
            while i < b.len() && !is_sep(b[i]) {
                i += 1;
            }
        }
        if i > start {
            result.push((start, i));
        }
        while i < b.len() && is_sep(b[i]) {
            i += 1;
        }
        not_first = true;
    }
    result
}

/// Appends the normalized `x` to `result`. `count` is the number of
/// components in `result`, and `absolute` is true if it is an absolute path.
fn add_normalized(x: &str, result: &mut String, count: &mut usize, absolute: &mut bool) {
    let ends_with_sep = |r: &String| r.as_bytes().last().is_some_and(|&c| is_sep(c));
    for (start, end) in components(x, *count > 0) {
        let part = &x[start..end];
        if *count == 0 && part.len() == 1 && is_sep(part.as_bytes()[0]) {
            if !ends_with_sep(result) {
                result.push(DIR_SEP);
            }
            *absolute = true;
        } else if part == ".." {
            if *count >= 1 {
                let b = result.as_bytes();
                let mut d = b.len();
                let min = *absolute as usize;
                while d >= 1 && d - 1 > min && !is_sep(b[d - 1]) {
                    d -= 1;
                }
                if d > 0 {
                    result.truncate(d - 1);
                    *count -= 1;
                }
            } else {
                if !result.is_empty() && !ends_with_sep(result) {
                    result.push(DIR_SEP);
                }
                result.push_str(part);
            }
        } else if part != "." {
            if !result.is_empty() && !ends_with_sep(result) {
                result.push(DIR_SEP);
            }
            result.push_str(part);
            *count += 1;
        }
    }
    if result.is_empty() && !x.is_empty() {
        result.push('.');
    }
}

/// Joins the paths in `parts`, normalizing the result.
pub fn join_all(parts: &[&str]) -> String {
    let mut result = String::new();
    let (mut count, mut absolute) = (0, false);
    for part in parts {
        let trailing = part.as_bytes().last().is_some_and(|&c| is_sep(c))
            || (part.is_empty() && result.as_bytes().last().is_some_and(|&c| is_sep(c)));
        normalize_path_end(&mut result, false);
        add_normalized(part, &mut result, &mut count, &mut absolute);
        normalize_path_end(&mut result, trailing);
    }
    result
}

pub fn join(head: impl AsRef<str>, tail: &str) -> String {
    join_all(&[head.as_ref(), tail])
}

/// Returns `path` relative to `base`, where `path` is inside `base`.
pub fn relative(path: &str, base: &str) -> String {
    let base = join_all(&[base]);
    Path::new(path)
        .strip_prefix(&base)
        .map_or(path.to_string(), |p| p.display().to_string())
}

pub fn file_exists(path: &str) -> bool {
    Path::new(path).is_file()
}

pub fn dir_exists(path: &str) -> bool {
    Path::new(path).is_dir()
}

/// Returns the parent directory of `path`.
pub fn parent(path: &str) -> String {
    Path::new(path)
        .parent()
        .map_or(String::new(), |p| p.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_examples() {
        assert_eq!(join("usr", "lib"), "usr/lib");
        assert_eq!(join("usr", "lib/"), "usr/lib/");
        assert_eq!(join("usr", ""), "usr");
        assert_eq!(join("usr/", ""), "usr/");
        assert_eq!(join("", ""), "");
        assert_eq!(join("", "lib"), "lib");
        assert_eq!(join("", "/lib"), "/lib");
        assert_eq!(join("usr/", "/lib"), "usr/lib");
        assert_eq!(join("usr/lib", "../bin"), "usr/bin");
        assert_eq!(join("./cfgt/../cfgt//", "config.json"), "cfgt/config.json");
        assert_eq!(join("./nonexist", "config.json"), "nonexist/config.json");
        assert_eq!(join(".", "config.json"), "./config.json");
        assert_eq!(join("../cfgt", "config.json"), "../cfgt/config.json");
        assert_eq!(join("/a/b", "c"), "/a/b/c");
    }
}
