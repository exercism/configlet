//! `configlet generate`: generate Concept Exercise `introduction.md` files
//! from `introduction.md.tpl` files.

use crate::cli::UpdateOptions;
use crate::log::{self, RED, colored};
use crate::path::{dir_exists, file_exists, join, join_all, relative};
use crate::types::TrackConfig;
use pulldown_cmark::HeadingLevel::{H1, H2};
use pulldown_cmark::{Event, Parser, Tag};
use std::collections::HashMap;
use std::ops::Range;

const WHITESPACE: [char; 6] = [' ', '\t', '\x0b', '\r', '\n', '\x0c'];

fn starts_with_at(s: &[u8], i: usize, prefix: &str) -> bool {
    s.get(i..)
        .is_some_and(|rest| rest.starts_with(prefix.as_bytes()))
}

/// Returns `s` without its first top-level heading, with `h2` (if any) as a
/// new second-level heading, with every other heading demoted, and
/// without leading and trailing whitespace.
///
/// Moves each link reference definition from `s` to `link_defs`.
fn alter_headings(s: &str, link_defs: &mut Vec<String>, h2: Option<&str>) -> String {
    let parser = Parser::new(s);
    let mut defs: Vec<Range<usize>> = parser
        .reference_definitions()
        .iter()
        .map(|(_, def)| def.span.clone())
        .collect();
    defs.sort_by_key(|span| span.start);

    // Each edit replaces a range of `s` with some text.
    let mut edits = vec![];
    let mut events = parser.into_offset_iter().peekable();
    let h2 = h2.map(|name| format!("## {name}\n")).unwrap_or_default();
    let is_h1 =
        |(event, _): &(Event, _)| matches!(event, Event::Start(Tag::Heading { level: H1, .. }));
    match events.next_if(is_h1) {
        Some((_, range)) => edits.push((range, h2)),
        None => edits.push((0..0, h2 + "\n")),
    }
    for (event, range) in events {
        // Setext headings (underlined with `===` or `---`) are left alone.
        if let Event::Start(Tag::Heading { .. }) = event
            && s[range.start..].starts_with('#')
        {
            edits.push((range.start..range.start, "#".to_string()));
        }
    }
    for span in defs {
        let def = s[span.clone()].trim().to_string();
        if !link_defs.contains(&def) {
            link_defs.push(def);
        }
        edits.push((span, String::new()));
    }
    edits.sort_by_key(|(range, _)| range.start);

    let mut result = String::with_capacity(s.len());
    let mut pos = 0;
    for (range, text) in edits {
        result.push_str(&s[pos..range.start]);
        result.push_str(&text);
        pos = range.end;
    }
    result.push_str(&s[pos..]);
    result.trim_matches(WHITESPACE).to_string()
}

/// Prints an error about the template at `path` to stderr.
fn write_error(description: &str, path: &str) {
    eprintln!(
        "{}",
        colored(&format!("{description}:"), RED, *log::COLOR_STDERR)
    );
    eprintln!("{path}\n");
}

fn concept_introduction(
    track_dir: &str,
    slug: &str,
    template_path: &str,
    link_defs: &mut Vec<String>,
    h2: Option<&str>,
) -> String {
    let concept_dir = join_all(&[track_dir, "concepts", slug]);
    if !dir_exists(&concept_dir) {
        write_error(
            &format!("Directory {concept_dir} not found for concept '{slug}'"),
            template_path,
        );
        std::process::exit(1);
    }
    let path = join(&concept_dir, "introduction.md");
    if !file_exists(&path) {
        write_error(
            &format!("File {path} not found for concept '{slug}'"),
            template_path,
        );
        std::process::exit(1);
    }
    alter_headings(&crate::fs::read(&path), link_defs, h2)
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
    track_dir: &str,
    template_path: &str,
    names: &HashMap<String, String>,
) -> String {
    let content = crate::fs::read(template_path);
    let b = content.as_bytes();
    let headings: Vec<_> = Parser::new(&content)
        .into_offset_iter()
        .filter_map(|(event, range)| match event {
            Event::Start(Tag::Heading { level, .. }) => Some((range.start, level)),
            _ => None,
        })
        .collect();
    let mut result: Vec<u8> = Vec::with_capacity(1024);
    let mut link_defs = vec![];
    let mut i = 0;
    while i < b.len() {
        let start = i;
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
                std::process::exit(1);
            };
            // If the placeholder is under a second-level heading, use that
            // heading in place of the concept's name.
            let h2 = match headings.iter().rfind(|(pos, _)| *pos < start) {
                Some((_, H2)) => None,
                _ => Some(name.as_str()),
            };
            result.extend_from_slice(
                concept_introduction(track_dir, &slug, template_path, &mut link_defs, h2)
                    .as_bytes(),
            );
        } else if i < b.len() {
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
    result
}

/// Returns the name of a directory, without any extension.
fn name_without_extension(dir: &str) -> &str {
    match dir.rfind('.') {
        Some(i) if i > 0 => &dir[..i],
        _ => dir,
    }
}

pub fn generate(track_dir: &str, opts: &UpdateOptions) {
    let track_config =
        TrackConfig::from_contents(&crate::fs::read(&join(track_dir, "config.json")));
    let names: HashMap<String, String> = track_config
        .concepts
        .into_iter()
        .map(|c| (c.slug, c.name))
        .collect();
    let exercises_dir = join_all(&[track_dir, "exercises", "concept"]);
    let mut to_write = vec![];
    for slug in crate::fs::sorted_subdirs(&exercises_dir) {
        if !opts.exercise.is_empty() && opts.exercise != name_without_extension(&slug) {
            continue;
        }
        let template_path = join_all(&[&exercises_dir, &slug, ".docs", "introduction.md.tpl"]);
        if !file_exists(&template_path) {
            continue;
        }
        let generated = generate_introduction(track_dir, &template_path, &names);
        let path = template_path.trim_end_matches(".tpl").to_string();
        let relative = relative(&path, track_dir);
        if !file_exists(&path) {
            log::normal(format!("Missing: {relative}"));
        } else if std::fs::read(&path).is_ok_and(|c| c == generated.as_bytes()) {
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
        return;
    }
    let s = if opts.exercise.is_empty() { "s" } else { "" };
    if !opts.update
        || !(opts.yes || crate::fmt::user_says_yes(&format!("Generate (update) the above file{s}")))
    {
        std::process::exit(1);
    }
    for (path, contents) in &to_write {
        log::detailed(format!("Generating: {path}"));
        crate::fs::write(path, contents);
    }
    let s = if to_write.len() > 1 { "s" } else { "" };
    log::normal(format!("Generated {} file{s}", to_write.len()));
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
        assert_eq!(alter_headings(s, &mut link_defs, None), expected);
        assert_eq!(
            alter_headings(s, &mut link_defs, Some("Maps")),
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
        assert_eq!(alter_headings(s, &mut link_defs, None), expected);
        assert!(link_defs.is_empty());
    }
}
