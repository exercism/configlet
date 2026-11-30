//! Syncing Practice Exercise `.docs/instructions.md` and
//! `.docs/introduction.md` files from problem-specifications.

use super::{SpecBySlug, padding, spec_slug, user_says_yes};
use crate::cli::{SyncKind, SyncOptions};
use crate::log;
use crate::path::{dir_exists, file_exists, join, parent};

/// Returns the contents of the problem-specifications doc at `path`. For a
/// `description.md` file, a starting "# Description" heading becomes
/// "# Instructions".
fn source_contents(path: &str, is_description: bool) -> Vec<u8> {
    let contents = std::fs::read(path).unwrap_or_default();
    const DESC: &[u8] = b"# Description";
    if is_description
        && contents.starts_with(DESC)
        && matches!(contents.get(DESC.len()), Some(b'\n' | b'\r'))
    {
        [b"# Instructions", &contents[DESC.len()..]].concat()
    } else {
        contents
    }
}

/// Checks the track doc at `dest` against the problem-specifications doc at
/// `source`, and adds it to `to_write` if it is unsynced.
fn check(
    to_write: &mut Vec<(String, Vec<u8>)>,
    source: &str,
    dest: String,
    slug: &str,
    name: &str,
    is_description: bool,
) {
    let contents = source_contents(source, is_description);
    if contents.is_empty() {
        log::normal(format!("[error] docs: empty source file: {source}"));
        return;
    }
    if file_exists(&dest) {
        if std::fs::read(&dest).is_ok_and(|c| c == contents) {
            log::detailed(format!("[skip] docs: {name} up-to-date: {slug}"));
            return;
        }
        log::normal(format!("[warn] docs: {name} unsynced: {}{slug}", padding()));
    } else if dir_exists(&parent(&dest)) {
        log::normal(format!("[warn] docs: {name} missing: {slug}"));
    } else {
        log::normal(format!("[warn] docs: missing .docs directory: {slug}"));
    }
    to_write.push((dest, contents));
}

/// Prints a message for each Practice Exercise with an outdated
/// `.docs/introduction.md` or `.docs/instructions.md` file, and updates them
/// if `--update` was passed and the user confirms. Returns true if the docs
/// are synced afterwards.
pub fn check_or_update(
    opts: &SyncOptions,
    slugs: &[String],
    practice_dir: &str,
    ps_exercises_dir: &str,
    spec_by_slug: &SpecBySlug,
) -> bool {
    let mut to_write = Vec::new();
    for slug in slugs {
        let source_dir = join(ps_exercises_dir, spec_slug(spec_by_slug, slug));
        if !dir_exists(&source_dir) {
            log::detailed(format!(
                "[skip] docs: exercise does not exist in problem-specifications: {slug}"
            ));
            continue;
        }
        let docs_dir = join(join(practice_dir, slug), ".docs");
        let instructions = join(&docs_dir, "instructions.md");
        let source = join(&source_dir, "instructions.md");
        if file_exists(&source) {
            check(
                &mut to_write,
                &source,
                instructions,
                slug,
                "instructions",
                false,
            );
        } else {
            let source = join(&source_dir, "description.md");
            if file_exists(&source) {
                check(
                    &mut to_write,
                    &source,
                    instructions,
                    slug,
                    "instructions",
                    true,
                );
            } else {
                log::normal(format!(
                    "[error] docs: missing upstream instructions or description file: {slug}"
                ));
            }
        }
        let source = join(&source_dir, "introduction.md");
        if file_exists(&source) {
            check(
                &mut to_write,
                &source,
                join(&docs_dir, "introduction.md"),
                slug,
                "introduction",
                false,
            );
        }
    }

    if to_write.is_empty() {
        return true;
    }
    if opts.update && (opts.yes || user_says_yes(SyncKind::Docs)) {
        for (path, contents) in &to_write {
            crate::fs::write(path, contents);
        }
        let s = if to_write.len() > 1 { "s" } else { "" };
        log::normal(format!(
            "Updated the docs for {} Practice Exercise{s}",
            to_write.len()
        ));
        return true;
    }
    false
}
