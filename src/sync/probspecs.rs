//! The cached clone of the problem-specifications repo, and its test cases.

use crate::cli::{show_error, show_error_without_help};
use crate::exec::{clone_exercism_repo, git, git_check};
use crate::json::Value;
use crate::log;
use crate::path::join_all;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

pub struct ProbSpecsDir(String);

/// Set to true after the first update of the cache, so that we update it at
/// most once per run.
static UPDATED: AtomicBool = AtomicBool::new(false);

/// Returns the user's cache directory, following the same rules as Nim's
/// `getCacheDir`.
fn user_cache_dir() -> PathBuf {
    let env = |key| std::env::var_os(key).map(PathBuf::from);
    if cfg!(windows) {
        env("LOCALAPPDATA").unwrap_or_default()
    } else {
        let default = if cfg!(target_os = "macos") {
            "Library/Caches"
        } else {
            ".cache"
        };
        env("XDG_CACHE_HOME").unwrap_or_else(|| env("HOME").unwrap_or_default().join(default))
    }
}

impl ProbSpecsDir {
    /// Returns the location of configlet's cached clone of problem-specifications.
    pub fn cache_dir() -> String {
        let base = user_cache_dir().display().to_string();
        join_all(&[&base, "exercism", "configlet", "problem-specifications"])
    }

    /// A placeholder, for when the sync scope does not use problem-specifications.
    pub fn unused() -> Self {
        ProbSpecsDir("this_will_not_be_used".into())
    }

    /// Returns the cached problem-specifications directory, after checking
    /// that it is valid. Unless `offline` is true, clones it if it does not
    /// exist, or else updates it.
    pub fn new(offline: bool) -> Self {
        let dir = Self::cache_dir();
        if crate::path::dir_exists(&dir) {
            validate(&dir, offline);
        } else if offline {
            eprintln!(
                "Error: --offline was passed, but there is no cached 'problem-specifications' repo at:\n  \
                 '{}'\n\
                 Please run once without --offline to clone 'problem-specifications' to that location.\n\n\
                 If you currently have no (or limited) network connectivity, but you do have a local\n\
                 'problem-specifications' elsewhere, you can copy it to the above location and then\n\
                 use it with --offline.",
                dir
            );
            std::process::exit(1);
        } else {
            if let Err(e) = std::fs::create_dir_all(crate::path::parent(&dir)) {
                eprintln!("Error: {e}");
                std::process::exit(1);
            }
            clone_exercism_repo("problem-specifications", &dir);
        }
        ProbSpecsDir(dir)
    }

    pub fn path(&self) -> &str {
        &self.0
    }
}

/// Runs `git` in `dir`, and exits if it fails.
fn git_in(dir: &str, args: &[&str], msg: &str) -> String {
    let mut all = vec!["-C", dir];
    all.extend_from_slice(args);
    git_check_or_exit(&all, args, msg)
}

fn git_check_or_exit(args: &[&str], shown_args: &[&str], msg: &str) -> String {
    if msg.is_empty() {
        // The error message shows the command without `-C <dir>`.
        let (output, code) = git(args);
        if code == 0 {
            return output;
        }
        eprintln!("{output}");
        eprintln!("Error when running `git {}`", shown_args.join(" "));
        show_error("")
    }
    git_check(args, msg).unwrap_or_else(|()| show_error(""))
}

/// Returns the name of the remote in `dir` that points to `location` at `host`.
pub fn name_of_remote(dir: &str, host: &str, location: &str) -> String {
    let msg = format!(
        "could not run `git remote -v` in the cached problem-specifications directory: '{dir}'"
    );
    let remotes = git_in(dir, &["remote", "-v"], &msg);
    for line in remotes.lines() {
        // A line is like "origin\thttps://github.com/exercism/problem-specifications (fetch)".
        let line = line.trim_start();
        let name_len = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(line.len());
        let (name, rest) = line.split_at(name_len);
        let url = rest.trim_start().strip_suffix("fetch)").unwrap_or_default();
        if !name.is_empty() && url.contains(host) && url.contains(location) {
            return name.to_string();
        }
    }
    show_error(&format!(
        "there is no remote that points to '{location}' at '{host}' in the cached \
         problem-specifications directory: '{dir}'"
    ))
}

/// Exits with an error if `dir` is not a valid problem-specifications repo
/// that is up to date with upstream.
fn validate(dir: &str, offline: bool) {
    const MAIN: &str = "main";
    let d = dir;
    log::detailed(format!("Using cached 'problem-specifications' dir: {d}"));

    // Check the root commit. A shallow clone is not supported.
    let root_commit = git_in(
        dir,
        &["rev-list", "--max-parents=0", "HEAD"],
        &format!(
            "the directory at the cached problem-specifications location is not a git repository: '{d}'"
        ),
    );
    if root_commit != "8ba81069dab8e96a53630f3e51446487b6ec9212\n" {
        show_error(&format!(
            "the git repo at the cached problem-specifications location has an unexpected initial commit: '{d}'"
        ));
    }

    // Exit if the working directory is not clean (allowing untracked files).
    git_in(
        dir,
        &["diff-index", "--quiet", "HEAD"],
        &format!("the cached problem-specifications working directory is not clean: '{d}'"),
    );

    if offline {
        // With `--offline`, don't checkout `main`. This lets a power user
        // checkout an older commit in the cached repo.
        git_in(
            dir,
            &["merge-base", "--is-ancestor", "HEAD", MAIN],
            &format!("the checked-out commit is not on the '{MAIN}'branch: '{d}'"),
        );
        return;
    }

    git_in(
        dir,
        &["checkout", MAIN],
        &format!(
            "failed to checkout '{MAIN}' in the cached problem-specifications directory: '{d}'"
        ),
    );
    // Don't assume that the remote is named 'origin'.
    let remote = name_of_remote(dir, "github.com", "exercism/problem-specifications");

    if !UPDATED.swap(true, Ordering::Relaxed) {
        log::normal("Updating cached 'problem-specifications' data...");
        let fetch_msg =
            format!("failed to fetch '{MAIN}' in problem-specifications directory: '{d}'");
        let fetch_args = ["-C", dir, "fetch", "--quiet", &remote, MAIN];
        if git_check(&fetch_args, &fetch_msg).is_err() {
            let format = "commit %H%nAuthor:     %an <%ae>%nCommitDate: %cD%n%n    %s";
            let commit = git_in(dir, &["log", "-n1", &format!("--format={format}")], "");
            let commit: Vec<String> = commit.trim().lines().map(|l| format!("    {l}")).collect();
            show_error_without_help(&format!(
                "Unable to update the problem-specifications cache.\n\n\
                 You can either:\n\n\
                 - ensure that you have network connectivity, and run the same configlet command again\n\
                 - or add the '--offline' option to skip updating the cache\n\n\
                 The most recent commit in the problem-specifications cache is:\n\n{}",
                commit.join("\n")
            ));
        }
    }

    git_in(
        dir,
        &["merge", "--ff-only", &format!("{remote}/{MAIN}")],
        &format!("failed to merge '{MAIN}' in problem-specifications directory: '{d}'"),
    );
}

/// A test case in a `canonical-data.json` file.
pub struct ProbSpecsTestCase {
    pub uuid: String,
    pub description: String,
    pub reimplements: Option<String>,
    /// The JSON of the test case, with the description prefixed by the
    /// descriptions of any enclosing groups.
    pub json: Value,
}

/// Appends every test case in `node` to `cases`, flattening nested cases.
fn flatten(
    mut node: Value,
    prefix: &str,
    cases: &mut Vec<ProbSpecsTestCase>,
) -> Result<(), String> {
    let get_str = |node: &Value, key: &str| -> Result<String, String> {
        node.get(key)
            .map(|v| v.as_str().to_string())
            .ok_or_else(|| format!("key not found: {key}"))
    };
    if node.has_key("uuid") {
        if let Value::Object(o) = &mut node
            && let Some((_, Value::String(d))) = o.0.iter_mut().find(|(k, _)| k == "description")
        {
            *d = format!("{prefix}{d}");
        }
        cases.push(ProbSpecsTestCase {
            uuid: get_str(&node, "uuid")?,
            description: get_str(&node, "description")?,
            reimplements: node.get("reimplements").map(|v| v.as_str().to_string()),
            json: node,
        });
    } else if node.has_key("cases") {
        let prefix = match node.get("description") {
            Some(d) => format!("{prefix}{} -> ", d.as_str()),
            None => prefix.to_string(),
        };
        let Some(Value::Array(children)) = node.get("cases").cloned() else {
            return Ok(());
        };
        for child in children {
            flatten(child, &prefix, cases)?;
        }
    }
    Ok(())
}

/// Returns the canonical test cases for the problem-specifications exercise
/// `slug`, or nothing if it has no canonical data.
pub fn canonical_tests(dir: &str, slug: &str) -> Vec<ProbSpecsTestCase> {
    let path = join_all(&[dir, "exercises", slug, "canonical-data.json"]);
    if !crate::path::file_exists(&path) {
        return vec![];
    }
    let mut contents = crate::fs::read(&path);
    if slug == "grains" {
        // Avoid integers that are too large for a 64-bit signed integer.
        contents = contents
            .replace("92233720368547758", "92233720368547758.0")
            .replace("184467440737095516", "184467440737095516.0");
    }
    let mut cases = vec![];
    crate::json::parse(&contents, &path)
        .and_then(|j| flatten(j, "", &mut cases))
        .unwrap_or_else(|e| show_error(&e));
    cases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_test_cases() {
        let (dir, _guard) =
            crate::test_support::prob_specs("daf620d47ed905409564dec5fa9610664e294bde");
        let slugs = crate::fs::sorted_subdirs(&format!("{dir}/exercises"));
        assert!(slugs.len() >= 116);
        let accumulate = canonical_tests(&dir, "accumulate");
        assert!(accumulate.len() >= 5);
        let expected = r#"{"uuid": "64d97c14-36dd-44a8-9621-2cecebd6ed23", "description": "accumulate empty",
            "property": "accumulate", "input": {"list": [], "accumulator": "(x) => x * x"}, "expected": []}"#;
        assert_eq!(
            accumulate[0].json,
            crate::json::parse(expected, "").unwrap()
        );
        let acronym = canonical_tests(&dir, "acronym");
        assert!(acronym.len() >= 9);
        let expected = r#"{"uuid": "1e22cceb-c5e4-4562-9afe-aef07ad1eaf4", "description": "basic",
            "property": "abbreviate", "input": {"phrase": "Portable Network Graphics"}, "expected": "PNG"}"#;
        assert_eq!(acronym[0].json, crate::json::parse(expected, "").unwrap());
        // Each description includes the descriptions of the enclosing groups.
        let high_scores = canonical_tests(&dir, "high-scores");
        assert!(
            high_scores.iter().any(
                |c| c.description == "Top 3 scores -> Personal top three from a list of scores"
            )
        );
    }
}
