//! The cached clone of the problem-specifications repo, and its test cases.

use crate::error::{Error, Result};
use crate::git::{clone_exercism_repo, run_in};
use crate::log;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct ProbSpecsDir(PathBuf);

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
    pub fn cache_dir() -> PathBuf {
        let dir = user_cache_dir().join("exercism/configlet/problem-specifications");
        crate::fs::normalize(dir)
    }

    /// A placeholder, for when the sync scope does not use problem-specifications.
    pub fn unused() -> Self {
        ProbSpecsDir("this_will_not_be_used".into())
    }

    /// Returns the cached problem-specifications directory, after checking
    /// that it is valid. Unless `offline` is true, clones it if it does not
    /// exist, or else updates it.
    pub fn new(offline: bool) -> Result<Self> {
        let dir = Self::cache_dir();
        if dir.is_dir() {
            validate(&dir, offline)?;
        } else if offline {
            return Err(Error::Message(format!(
                "Error: --offline was passed, but there is no cached 'problem-specifications' repo at:\n  \
                 '{}'\n\
                 Please run once without --offline to clone 'problem-specifications' to that location.\n\n\
                 If you currently have no (or limited) network connectivity, but you do have a local\n\
                 'problem-specifications' elsewhere, you can copy it to the above location and then\n\
                 use it with --offline.",
                dir.display()
            )));
        } else {
            if let Some(parent) = dir.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| Error::Message(format!("Error: {e}")))?;
            }
            clone_exercism_repo("problem-specifications", &dir)?;
        }
        Ok(ProbSpecsDir(dir))
    }

    pub fn exercises_dir(&self) -> PathBuf {
        self.0.join("exercises")
    }

    /// Returns the canonical test cases of the exercise `slug`, or nothing
    /// if it has no canonical data.
    pub fn canonical_tests(&self, slug: &str) -> Result<Vec<ProbSpecsTestCase>> {
        let path = self.exercises_dir().join(slug).join("canonical-data.json");
        if !path.is_file() {
            return Ok(vec![]);
        }
        let mut cases = vec![];
        serde_json::from_str(&crate::fs::read(&path)?)
            .map_err(|e| format!("{}: {e}", path.display()))
            .and_then(|j| flatten(j, "", &mut cases))
            .map_err(Error::Usage)?;
        Ok(cases)
    }
}

/// Returns the name of the remote in `dir` that points to `location` at `host`.
fn name_of_remote(dir: &Path, host: &str, location: &str) -> Result<String> {
    let d = dir.display();
    let msg = format!(
        "could not run `git remote -v` in the cached problem-specifications directory: '{d}'"
    );
    let remotes = run_in(dir, &["remote", "-v"], &msg)?;
    for line in remotes.lines() {
        // A line is like "origin\thttps://github.com/exercism/problem-specifications (fetch)".
        let line = line.trim_start();
        let name_len = line
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(line.len());
        let (name, rest) = line.split_at(name_len);
        let url = rest.trim_start().strip_suffix("fetch)").unwrap_or_default();
        if !name.is_empty() && url.contains(host) && url.contains(location) {
            return Ok(name.to_string());
        }
    }
    Err(Error::Usage(format!(
        "there is no remote that points to '{location}' at '{host}' in the cached \
         problem-specifications directory: '{d}'"
    )))
}

/// Returns an error if `dir` is not a valid problem-specifications repo
/// that is up to date with upstream.
fn validate(dir: &Path, offline: bool) -> Result {
    const MAIN: &str = "main";
    let d = dir.display();
    log::detailed(format!("Using cached 'problem-specifications' dir: {d}"));

    // Check the root commit. A shallow clone is not supported.
    let root_commit = run_in(
        dir,
        &["rev-list", "--max-parents=0", "HEAD"],
        &format!(
            "the directory at the cached problem-specifications location is not a git repository: '{d}'"
        ),
    )?;
    if root_commit != "8ba81069dab8e96a53630f3e51446487b6ec9212\n" {
        return Err(Error::Usage(format!(
            "the git repo at the cached problem-specifications location has an unexpected initial commit: '{d}'"
        )));
    }

    // Return an error if the working directory is not clean (allowing untracked files).
    run_in(
        dir,
        &["diff-index", "--quiet", "HEAD"],
        &format!("the cached problem-specifications working directory is not clean: '{d}'"),
    )?;

    if offline {
        // With `--offline`, don't checkout `main`. This lets a power user
        // checkout an older commit in the cached repo.
        run_in(
            dir,
            &["merge-base", "--is-ancestor", "HEAD", MAIN],
            &format!("the checked-out commit is not on the '{MAIN}'branch: '{d}'"),
        )?;
        return Ok(());
    }

    run_in(
        dir,
        &["checkout", MAIN],
        &format!(
            "failed to checkout '{MAIN}' in the cached problem-specifications directory: '{d}'"
        ),
    )?;
    // Don't assume that the remote is named 'origin'.
    let remote = name_of_remote(dir, "github.com", "exercism/problem-specifications")?;

    log::normal("Updating cached 'problem-specifications' data...");
    let fetch_msg = format!("failed to fetch '{MAIN}' in problem-specifications directory: '{d}'");
    if run_in(dir, &["fetch", "--quiet", &remote, MAIN], &fetch_msg).is_err() {
        let format = "commit %H%nAuthor:     %an <%ae>%nCommitDate: %cD%n%n    %s";
        let commit = run_in(dir, &["log", "-n1", &format!("--format={format}")], "")?;
        let commit: Vec<String> = commit.trim().lines().map(|l| format!("    {l}")).collect();
        return Err(Error::Fatal(format!(
            "Unable to update the problem-specifications cache.\n\n\
             You can either:\n\n\
             - ensure that you have network connectivity, and run the same configlet command again\n\
             - or add the '--offline' option to skip updating the cache\n\n\
             The most recent commit in the problem-specifications cache is:\n\n{}",
            commit.join("\n")
        )));
    }

    run_in(
        dir,
        &["merge", "--ff-only", &format!("{remote}/{MAIN}")],
        &format!("failed to merge '{MAIN}' in problem-specifications directory: '{d}'"),
    )?;
    Ok(())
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
) -> std::result::Result<(), String> {
    let get_str = |node: &Value, key: &str| -> std::result::Result<String, String> {
        node.get(key)
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .ok_or_else(|| format!("key not found: {key}"))
    };
    if node.get("uuid").is_some() {
        if let Some(Value::String(d)) = node.get_mut("description") {
            *d = format!("{prefix}{d}");
        }
        cases.push(ProbSpecsTestCase {
            uuid: get_str(&node, "uuid")?,
            description: get_str(&node, "description")?,
            reimplements: node
                .get("reimplements")
                .map(|v| v.as_str().unwrap_or_default().to_string()),
            json: node,
        });
    } else if node.get("cases").is_some() {
        let prefix = match node.get("description") {
            Some(d) => format!("{prefix}{} -> ", d.as_str().unwrap_or_default()),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_test_cases() {
        let (dir, _guard) =
            crate::test_support::prob_specs("daf620d47ed905409564dec5fa9610664e294bde");
        let dir = ProbSpecsDir(dir.into());
        let slugs = crate::fs::sorted_subdirs(&dir.exercises_dir());
        assert!(slugs.len() >= 116);
        let canonical_tests = |slug| dir.canonical_tests(slug).unwrap();
        let accumulate = canonical_tests("accumulate");
        assert!(accumulate.len() >= 5);
        let expected = r#"{"uuid": "64d97c14-36dd-44a8-9621-2cecebd6ed23", "description": "accumulate empty",
            "property": "accumulate", "input": {"list": [], "accumulator": "(x) => x * x"}, "expected": []}"#;
        assert_eq!(
            accumulate[0].json,
            serde_json::from_str::<Value>(expected).unwrap()
        );
        let acronym = canonical_tests("acronym");
        assert!(acronym.len() >= 9);
        let expected = r#"{"uuid": "1e22cceb-c5e4-4562-9afe-aef07ad1eaf4", "description": "basic",
            "property": "abbreviate", "input": {"phrase": "Portable Network Graphics"}, "expected": "PNG"}"#;
        assert_eq!(
            acronym[0].json,
            serde_json::from_str::<Value>(expected).unwrap()
        );
        // Each description includes the descriptions of the enclosing groups.
        let high_scores = canonical_tests("high-scores");
        assert!(
            high_scores.iter().any(
                |c| c.description == "Top 3 scores -> Personal top three from a list of scores"
            )
        );
    }
}
