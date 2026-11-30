//! Syncing Practice Exercise `.docs/instructions.md` and
//! `.docs/introduction.md` files from problem-specifications.

use super::{Context, padding};
use crate::cli::SyncKind;
use crate::error::Result;
use crate::log;
use std::path::{Path, PathBuf};

/// Returns the contents of the problem-specifications doc at `path`. For a
/// `description.md` file, a starting "# Description" heading becomes
/// "# Instructions".
fn source_contents(path: &Path, is_description: bool) -> Vec<u8> {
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
    to_write: &mut Vec<(PathBuf, Vec<u8>)>,
    source: &Path,
    dest: PathBuf,
    slug: &str,
    name: &str,
    is_description: bool,
) {
    let contents = source_contents(source, is_description);
    if contents.is_empty() {
        log::normal(format!(
            "[error] docs: empty source file: {}",
            source.display()
        ));
        return;
    }
    if dest.is_file() {
        if crate::fs::has_contents(&dest, &contents) {
            log::detailed(format!("[skip] docs: {name} up-to-date: {slug}"));
            return;
        }
        log::normal(format!("[warn] docs: {name} unsynced: {}{slug}", padding()));
    } else if dest.parent().is_some_and(Path::is_dir) {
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
pub(super) fn check_or_update(ctx: &Context) -> Result<bool> {
    let mut to_write = Vec::new();
    for slug in &ctx.slugs.practice {
        let source_dir = ctx.spec_dir(slug);
        if !source_dir.is_dir() {
            log::detailed(format!(
                "[skip] docs: exercise does not exist in problem-specifications: {slug}"
            ));
            continue;
        }
        let docs_dir = ctx.practice_dir(slug).join(".docs");
        let instructions = docs_dir.join("instructions.md");
        let source = source_dir.join("instructions.md");
        let description = source_dir.join("description.md");
        if source.is_file() {
            check(
                &mut to_write,
                &source,
                instructions,
                slug,
                "instructions",
                false,
            );
        } else if description.is_file() {
            check(
                &mut to_write,
                &description,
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
        let source = source_dir.join("introduction.md");
        if source.is_file() {
            let dest = docs_dir.join("introduction.md");
            check(&mut to_write, &source, dest, slug, "introduction", false);
        }
    }

    if to_write.is_empty() {
        return Ok(true);
    }
    if !ctx.should_update(SyncKind::Docs)? {
        return Ok(false);
    }
    for (path, contents) in &to_write {
        crate::fs::write(path, contents)?;
    }
    let s = if to_write.len() > 1 { "s" } else { "" };
    log::normal(format!(
        "Updated the docs for {} Practice Exercise{s}",
        to_write.len()
    ));
    Ok(true)
}
