//! `configlet generate`: generate Concept Exercise `introduction.md` files
//! from `introduction.md.tpl` files.

use crate::cli::UpdateOptions;
use crate::config::TrackConfig;
use crate::error::{Error, Result};
use crate::log::{self, RED, colored};
use std::collections::HashMap;
use std::path::Path;

const WHITESPACE: [char; 6] = [' ', '\t', '\x0b', '\r', '\n', '\x0c'];

fn starts_with_at(s: &[u8], i: usize, prefix: &str) -> bool {
    s.get(i..)
        .is_some_and(|rest| rest.starts_with(prefix.as_bytes()))
}

/// Returns `s` without its first top-level heading, with `h2` (if not empty)
/// as a new second-level heading, with every other heading demoted, and
/// without leading and trailing whitespace. Headings inside code blocks and
/// HTML comments are left alone.
///
/// Moves each link reference definition from `s` to `link_defs`.
fn alter_headings(s: &str, link_defs: &mut Vec<String>, h2: &str) -> String {
    let b = s.as_bytes();
    let mut result: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = b
        .iter()
        .take_while(|c| WHITESPACE.contains(&(**c as char)))
        .count();
    // Skip the top-level heading (if any).
    if starts_with_at(b, i, "# ") {
        i += b[i..].iter().take_while(|&&c| c != b'\n').count();
    }
    if !h2.is_empty() {
        result.extend_from_slice(format!("## {h2}").as_bytes());
    }
    let find_from = |pat: &[u8], from: usize| -> Option<usize> {
        b.get(from..)?
            .windows(pat.len())
            .position(|w| w == pat)
            .map(|p| p + from)
    };
    let (mut in_backticks, mut in_tildes, mut in_comment) = (false, false, false);
    while i < b.len() {
        result.push(b[i]);
        if b[i] == b'\n' {
            let in_block = in_backticks || in_tildes || in_comment;
            if starts_with_at(b, i + 1, "#") && !in_block {
                result.push(b'#');
            } else if starts_with_at(b, i + 1, "[") && !in_block {
                let end = find_from(b"]:", i + 2);
                let newline = find_from(b"\n", i + 2);
                if let (Some(j), Some(nl)) = (end, newline)
                    && j > i + 2
                    && j < nl
                {
                    let line_end = find_from(b"\n", i + 1).unwrap_or(b.len());
                    let line = String::from_utf8_lossy(&b[i + 1..line_end]).into_owned();
                    i = line_end - 1;
                    if !link_defs.contains(&line) {
                        link_defs.push(line);
                    }
                }
            } else if starts_with_at(b, i + 1, "```") {
                in_backticks = !in_backticks;
            } else if starts_with_at(b, i + 1, "~~~") {
                in_tildes = !in_tildes;
            } else if starts_with_at(b, i + 1, "<!--") {
                in_comment = true;
            }
        } else if in_comment && starts_with_at(b, i, "-->") {
            in_comment = false;
        }
        i += 1;
    }
    String::from_utf8_lossy(&result)
        .trim_matches(WHITESPACE)
        .to_string()
}

/// Prints an error about the template at `path` to stderr.
fn write_error(description: &str, path: &Path) {
    eprintln!(
        "{}",
        colored(&format!("{description}:"), RED, *log::COLOR_STDERR)
    );
    eprintln!("{}\n", path.display());
}

fn concept_introduction(
    track_dir: &Path,
    slug: &str,
    template_path: &Path,
    link_defs: &mut Vec<String>,
    h2: &str,
) -> Result<String> {
    let concept_dir = track_dir.join("concepts").join(slug);
    if !concept_dir.is_dir() {
        let msg = format!(
            "Directory {} not found for concept '{slug}'",
            concept_dir.display()
        );
        write_error(&msg, template_path);
        return Err(Error::Failed);
    }
    let path = concept_dir.join("introduction.md");
    if !path.is_file() {
        let msg = format!("File {} not found for concept '{slug}'", path.display());
        write_error(&msg, template_path);
        return Err(Error::Failed);
    }
    Ok(alter_headings(&crate::fs::read(&path)?, link_defs, h2))
}

/// Matches a placeholder like `%{concept:some-slug}` at `i`, allowing spaces
/// after the opening brace, around the colon, and before the closing brace.
/// Returns the slug. Like Nim's `scanp`, `i` stays where the match failed.
fn scan_placeholder(s: &[u8], i: &mut usize) -> Option<String> {
    let skip_spaces = |i: &mut usize| {
        while s.get(*i) == Some(&b' ') {
            *i += 1;
        }
    };
    if !starts_with_at(s, *i, "%{") {
        return None;
    }
    *i += 2;
    skip_spaces(i);
    if !starts_with_at(s, *i, "concept") {
        return None;
    }
    *i += 7;
    skip_spaces(i);
    if s.get(*i) != Some(&b':') {
        return None;
    }
    *i += 1;
    skip_spaces(i);
    let start = *i;
    while s
        .get(*i)
        .is_some_and(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'-'))
    {
        *i += 1;
    }
    if *i == start {
        return None;
    }
    let slug = String::from_utf8_lossy(&s[start..*i]).into_owned();
    skip_spaces(i);
    if s.get(*i) != Some(&b'}') {
        return None;
    }
    *i += 1;
    Some(slug)
}

/// Returns the `introduction.md` contents for the template at `template_path`.
fn generate_introduction(
    track_dir: &Path,
    template_path: &Path,
    names: &HashMap<String, String>,
) -> Result<String> {
    let content = crate::fs::read(template_path)?;
    let b = content.as_bytes();
    let mut result: Vec<u8> = Vec::with_capacity(1024);
    let mut heading_level = 1;
    let mut link_defs = vec![];
    let mut i = 0;
    while i < b.len() {
        if let Some(slug) = scan_placeholder(b, &mut i) {
            if slug.starts_with('-') || slug.ends_with('-') || slug.contains("--") {
                write_error(
                    &format!(
                        "Concept '{slug}' is invalid. A slug cannot start or end with a '-', or contain consecutive '-' characters"
                    ),
                    template_path,
                );
            }
            let Some(name) = names.get(&slug) else {
                write_error(
                    &format!("Concept '{slug}' does not exist in track config.json"),
                    template_path,
                );
                return Err(Error::Failed);
            };
            let h2 = if heading_level == 2 { "" } else { name };
            let intro = concept_introduction(track_dir, &slug, template_path, &mut link_defs, h2)?;
            result.extend_from_slice(intro.as_bytes());
        } else if i < b.len() {
            if starts_with_at(b, i, "\n#") {
                heading_level = b[i + 1..].iter().take_while(|&&c| c == b'#').count();
            }
            result.push(b[i]);
            i += 1;
        }
    }
    let mut result = String::from_utf8_lossy(&result)
        .trim_matches(WHITESPACE)
        .to_string();
    result.push('\n');
    if !link_defs.is_empty() {
        result.push('\n');
        for def in link_defs {
            result.push_str(&def);
            result.push('\n');
        }
    }
    Ok(result)
}

/// Returns the name of a directory, without any extension.
fn name_without_extension(dir: &str) -> &str {
    match dir.rfind('.') {
        Some(i) if i > 0 => &dir[..i],
        _ => dir,
    }
}

pub fn generate(track_dir: &Path, opts: &UpdateOptions) -> Result {
    let track_config =
        TrackConfig::from_contents(&crate::fs::read(&track_dir.join("config.json"))?)?;
    let names: HashMap<String, String> = track_config
        .concepts
        .into_iter()
        .map(|c| (c.slug, c.name))
        .collect();
    let exercises_dir = track_dir.join("exercises").join("concept");
    let mut to_write = vec![];
    for slug in crate::fs::sorted_subdirs(&exercises_dir) {
        if !opts.exercise.is_empty() && opts.exercise != name_without_extension(&slug) {
            continue;
        }
        let template_path = exercises_dir
            .join(&slug)
            .join(".docs")
            .join("introduction.md.tpl");
        if !template_path.is_file() {
            continue;
        }
        let generated = generate_introduction(track_dir, &template_path, &names)?;
        let path = template_path.with_extension("");
        let relative = path.strip_prefix(track_dir).unwrap_or(&path).display();
        if !path.is_file() {
            log::normal(format!("Missing: {relative}"));
        } else if crate::fs::has_contents(&path, &generated) {
            log::detailed(format!("Up-to-date: {relative}"));
            continue;
        } else {
            log::normal(format!("Outdated: {relative}"));
        }
        to_write.push((path, generated));
    }

    if to_write.is_empty() {
        let wording = if opts.exercise.is_empty() {
            "Every".into()
        } else {
            format!("The `{}`", opts.exercise)
        };
        log::normal(format!("{wording} introduction file is up-to-date!"));
        return Ok(());
    }
    let s = if opts.exercise.is_empty() { "s" } else { "" };
    let question = format!("Generate (update) the above file{s}");
    if !crate::prompt::should_update(opts.update, opts.yes, &question)? {
        return Err(Error::Failed);
    }
    for (path, contents) in &to_write {
        log::detailed(format!("Generating: {}", path.display()));
        crate::fs::write(path, contents)?;
    }
    let s = if to_write.len() > 1 { "s" } else { "" };
    log::normal(format!("Generated {} file{s}", to_write.len()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alter_headings_demotes_headings() {
        let s = "# Heading 1

The quick brown fox jumps over a lazy dog.

The five boxing wizards jump quickly.

## Heading 2

The quick brown fox jumps over a lazy dog.

<!--
# This line is not a heading
This line is in an HTML comment block -->

### Heading 3

The quick brown fox jumps over a lazy dog.

```nim
# This line is not a heading
echo \"hi\"
```

## Heading 4

The quick brown fox jumps over a lazy dog.

~~~nim
# This line is not a heading
echo \"hi\"
~~~
";
        let expected = "The quick brown fox jumps over a lazy dog.

The five boxing wizards jump quickly.

### Heading 2

The quick brown fox jumps over a lazy dog.

<!--
# This line is not a heading
This line is in an HTML comment block -->

#### Heading 3

The quick brown fox jumps over a lazy dog.

```nim
# This line is not a heading
echo \"hi\"
```

### Heading 4

The quick brown fox jumps over a lazy dog.

~~~nim
# This line is not a heading
echo \"hi\"
~~~";
        let mut link_defs = vec![];
        assert_eq!(alter_headings(s, &mut link_defs, ""), expected);
        assert_eq!(
            alter_headings(s, &mut link_defs, "Maps"),
            format!("## Maps\n\n{expected}")
        );
        assert!(link_defs.is_empty());
    }

    #[test]
    fn alter_headings_keeps_link_definition_inside_block() {
        let s = "# Heading 1

~~~~exercism/note
See the [foo docs][foo-docs] for more details.

[foo-docs]: https://example.com
~~~~
";
        let expected = "~~~~exercism/note
See the [foo docs][foo-docs] for more details.

[foo-docs]: https://example.com
~~~~";
        let mut link_defs = vec![];
        assert_eq!(alter_headings(s, &mut link_defs, ""), expected);
        assert!(link_defs.is_empty());
    }
}
