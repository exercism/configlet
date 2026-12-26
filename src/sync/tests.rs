//! Syncing Practice Exercise `.meta/tests.toml` files with the canonical test
//! cases in problem-specifications.

use super::Context;
use crate::cli::TestsMode;
use crate::error::{Error, Result};
use crate::log;
use crate::probspecs::ProbSpecsTestCase;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
struct TrackTests {
    included: HashSet<String>,
    excluded: HashSet<String>,
    descriptions: HashMap<String, String>,
}

fn parse_toml(path: &Path) -> Result<toml::Table> {
    crate::fs::read(path)?
        .parse()
        .map_err(|e: toml::de::Error| {
            Error::Message(format!(
                "\nError: A 'tests.toml' file contains invalid TOML:\n{}\n\n\
             The expected 'tests.toml' format is documented in\n\
             https://exercism.org/docs/building/configlet/sync#h-tests",
                e.to_string().trim_end()
            ))
        })
}

/// Returns the included and excluded test cases in the `tests.toml` file at
/// `path`, and their descriptions.
fn parse_tests_toml(path: &Path) -> Result<TrackTests> {
    let mut tests = TrackTests::default();
    if !path.is_file() {
        return Ok(tests);
    }
    for (uuid, val) in parse_toml(path)? {
        if let Some(toml::Value::String(d)) = val.get("description") {
            tests.descriptions.insert(uuid.clone(), d.clone());
        }
        match val.get("include") {
            None => drop(tests.included.insert(uuid)),
            Some(toml::Value::Boolean(true)) => drop(tests.included.insert(uuid)),
            Some(toml::Value::Boolean(false)) => drop(tests.excluded.insert(uuid)),
            Some(v) => eprintln!(
                "Error: the value of an `include` key is `{}`, but it must be a bool:\n{}",
                toml_string(v),
                path.display()
            ),
        }
    }
    Ok(tests)
}

/// A Practice Exercise, with its canonical test cases.
struct Exercise {
    slug: String,
    included: HashSet<String>,
    excluded: HashSet<String>,
    missing: HashSet<String>,
    /// The description in `tests.toml` of each test case with a different
    /// description in problem-specifications, keyed by UUID.
    renamed: HashMap<String, String>,
    test_cases: Vec<ProbSpecsTestCase>,
}

impl Exercise {
    fn reimplemented<'a>(&'a self, case: &ProbSpecsTestCase) -> Option<&'a ProbSpecsTestCase> {
        let uuid = case.reimplements.as_ref()?;
        self.test_cases.iter().find(|c| &c.uuid == uuid)
    }

    fn wording(&self) -> &'static str {
        if self.missing.len() == 1 {
            "test case"
        } else {
            "test cases"
        }
    }

    fn renamed_wording(&self) -> String {
        let n = self.renamed.len();
        let s = if n == 1 { "" } else { "s" };
        format!("{n} test case description{s}")
    }

    fn is_synced(&self) -> bool {
        self.missing.is_empty() && self.renamed.is_empty()
    }
}

/// Returns each Practice Exercise to sync, with its test cases.
fn find_exercises(ctx: &Context) -> Result<Vec<Exercise>> {
    let mut exercises = vec![];
    for slug in &ctx.slugs.practice {
        let track = parse_tests_toml(&tests_path(ctx, slug))?;
        let test_cases = ctx.prob_specs.canonical_tests(ctx.spec_slug(slug))?;
        let mut e = Exercise {
            slug: slug.clone(),
            included: HashSet::new(),
            excluded: HashSet::new(),
            missing: HashSet::new(),
            renamed: HashMap::new(),
            test_cases: vec![],
        };
        for case in &test_cases {
            let uuid = case.uuid.clone();
            if !track.included.contains(&uuid) && !track.excluded.contains(&uuid) {
                e.missing.insert(uuid);
                continue;
            }
            let description = track.descriptions.get(&uuid);
            if description != Some(&case.description) {
                e.renamed
                    .insert(uuid.clone(), description.cloned().unwrap_or_default());
            }
            if track.included.contains(&uuid) {
                e.included.insert(uuid);
            } else {
                e.excluded.insert(uuid);
            }
        }
        e.test_cases = test_cases;
        exercises.push(e);
    }
    Ok(exercises)
}

fn tests_path(ctx: &Context, slug: &str) -> PathBuf {
    ctx.practice_dir(slug).join(".meta").join("tests.toml")
}

/// Returns a TOML value as written by the `parsetoml` Nim library.
fn toml_string(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => format!("\"{s}\""),
        toml::Value::Integer(n) => n.to_string(),
        toml::Value::Float(x) => format_float(*x),
        toml::Value::Boolean(b) => b.to_string(),
        toml::Value::Datetime(d) => d.to_string(),
        toml::Value::Array(a) => {
            if a.is_empty() {
                "[]".into()
            } else if a[0].is_table() {
                a.iter().map(toml_string).collect::<Vec<_>>().join("\n")
            } else {
                format!(
                    "[{}]",
                    a.iter().map(toml_string).collect::<Vec<_>>().join(", ")
                )
            }
        }
        toml::Value::Table(t) => table_string(t, ""),
    }
}

/// Formats a float like Nim does: the shortest representation that
/// round-trips, in positional notation when the decimal point is near the
/// digits, and always with a `.` or an exponent.
pub fn format_float(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.into();
    }
    let sci = format!("{:e}", x.abs()); // For example, "1.2345e-7".
    let (mantissa, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits = mantissa.replace('.', "");
    let sign = if x.is_sign_negative() { "-" } else { "" };
    if x == 0.0 {
        return format!("{sign}0.0");
    }
    let point = exp + 1; // The position of the decimal point within `digits`.
    let n = digits.len() as i32;
    if (-6..=17).contains(&point) {
        if point <= 0 {
            format!("{sign}0.{}{digits}", "0".repeat(-point as usize))
        } else if point >= n {
            format!("{sign}{digits}{}.0", "0".repeat((point - n) as usize))
        } else {
            let (int, frac) = digits.split_at(point as usize);
            format!("{sign}{int}.{frac}")
        }
    } else {
        let exp_sign = if exp < 0 { '-' } else { '+' };
        format!("{sign}{mantissa}e{exp_sign}{}", exp.abs())
    }
}

fn table_string(t: &toml::Table, parents: &str) -> String {
    let mut result = String::new();
    let mut subtables = vec![];
    for (key, value) in t {
        match value {
            toml::Value::Table(sub) => subtables.push((key, sub)),
            toml::Value::Array(a) if a.first().is_some_and(toml::Value::is_table) => {
                for table in a {
                    result.push_str(&format!("[[{key}]]\n{}\n", toml_string(table)));
                }
            }
            _ => result.push_str(&format!("{key} = {}\n", toml_string(value))),
        }
    }
    for (key, sub) in subtables {
        let full_key = if parents.is_empty() {
            key.clone()
        } else {
            format!("{parents}.{key}")
        };
        if sub.values().any(|v| !v.is_table()) {
            result.push_str(&format!("[{full_key}]\n{}\n", table_string(sub, &full_key)));
        } else {
            result.push_str(&table_string(sub, &full_key));
        }
    }
    result
}

/// Returns a value to preserve in a `tests.toml` file, writing a multi-line
/// string as a multi-line TOML string, and an array with one item per line.
fn pretty_toml_string(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) if s.contains('\n') => format!("\"\"\"\n{s}\"\"\""),
        toml::Value::String(s) => format!("\"{s}\""),
        toml::Value::Array(a) if a.is_empty() => "[]".into(),
        toml::Value::Array(a) => {
            let items: String = a
                .iter()
                .map(|item| format!("  {},\n", toml_string(item)))
                .collect();
            format!("[\n{items}]")
        }
        _ => toml_string(v),
    }
}

/// Returns the new contents of the `tests.toml` file at `path` for `e`. Each
/// `description` and `reimplements` comes from problem-specifications, any
/// `include = true` is removed, and any other key/value pair is preserved.
fn to_toml(e: &Exercise, path: &Path) -> Result<String> {
    let mut result = String::from(
        "# This is an auto-generated file.
#
# Regenerating this file via `configlet sync` will:
# - Recreate every `description` key/value pair
# - Recreate every `reimplements` key/value pair, where they exist in problem-specifications
# - Remove any `include = true` key/value pair (an omitted `include` key implies inclusion)
# - Preserve any other key/value pair
#
# As user-added comments (using the # character) will be removed when this file
# is regenerated, comments can be added via a `comment` key.

",
    );
    let current = if path.is_file() {
        Some(parse_toml(path)?)
    } else {
        None
    };
    for case in e.test_cases.iter().filter(|c| !e.missing.contains(&c.uuid)) {
        result.push_str(&format!(
            "[{}]\ndescription = \"{}\"\n",
            case.uuid, case.description
        ));
        if e.excluded.contains(&case.uuid) {
            result.push_str("include = false\n");
        }
        if let Some(r) = e.reimplemented(case) {
            result.push_str(&format!("reimplements = \"{}\"\n", r.uuid));
        }
        if let Some(toml::Value::Table(t)) = current.as_ref().and_then(|c| c.get(&case.uuid)) {
            for (k, v) in t {
                if !matches!(k.as_str(), "description" | "include" | "reimplements") {
                    result.push_str(&format!("{k} = {}\n", pretty_toml_string(v)));
                }
            }
        }
        result.push('\n');
    }
    result.pop();
    Ok(result)
}

fn check(exercises: &[Exercise]) -> bool {
    let mut synced = true;
    for e in exercises {
        if e.test_cases.is_empty() {
            log::detailed!("[skip] {}: does not have canonical data", e.slug);
        } else if e.is_synced() {
            log::detailed!("[skip] {}: tests are up to date", e.slug);
        } else {
            synced = false;
            if !e.missing.is_empty() {
                log::normal!(
                    "[warn] {}: missing {} {}",
                    e.slug,
                    e.missing.len(),
                    e.wording()
                );
                for case in e.test_cases.iter().filter(|c| e.missing.contains(&c.uuid)) {
                    log::normal!("       - {} ({})", case.description, case.uuid);
                }
            }
            if !e.renamed.is_empty() {
                log::normal!("[warn] {}: {} changed", e.slug, e.renamed_wording());
                for case in &e.test_cases {
                    if let Some(old) = e.renamed.get(&case.uuid) {
                        log::normal!(
                            "       - \"{old}\" -> \"{}\" ({})",
                            case.description,
                            case.uuid
                        );
                    }
                }
            }
        }
    }
    synced
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap()
}

enum Decision {
    Include,
    Exclude,
    Skip,
    Replace,
}

/// Asks the user whether to include a missing test case.
fn choose(e: &Exercise, case: &ProbSpecsTestCase) -> Result<Decision> {
    let reimplemented = e.reimplemented(case);
    match reimplemented {
        None => eprint!(
            "The following test case is missing:\n{}\n\nDo you want to include the test case ([y]es/[n]o/[s]kip)? ",
            pretty(&case.json)
        ),
        Some(r) => eprint!(
            "The following test case is missing:\n{}\n\nIt reimplements this test case:\n{}\n\n\
             Do you want to replace the existing test case ([y]es/[n]o/[s]kip)? ",
            pretty(&case.json),
            pretty(&r.json)
        ),
    }
    let decision = match crate::prompt::read_line()?.as_str() {
        "y" | "yes" if reimplemented.is_some() => Decision::Replace,
        "y" | "yes" => Decision::Include,
        "n" | "no" => Decision::Exclude,
        "s" | "skip" => Decision::Skip,
        _ => {
            eprintln!("Unknown response. Skipping test case...");
            Decision::Skip
        }
    };
    eprint!("\n\n");
    Ok(decision)
}

/// Adds the missing test cases of `e` to its `tests.toml` file, according to
/// the tests mode, and updates any changed descriptions. Returns true if no
/// test cases are missing afterwards.
fn update_exercise(ctx: &Context, mut e: Exercise) -> Result<bool> {
    let mode = ctx.opts.tests;
    let n = e.missing.len();
    let wording = e.wording();
    if n > 0 {
        match mode {
            TestsMode::Include => {
                log::normal!("[info] {}: included {n} missing {wording}", e.slug)
            }
            TestsMode::Exclude => {
                log::normal!("[info] {}: excluded {n} missing {wording}", e.slug)
            }
            TestsMode::Choose => log::normal!("[warn] {}: missing {n} {wording}", e.slug),
        }
    }
    if !e.renamed.is_empty() {
        log::normal!("[info] {}: updated {}", e.slug, e.renamed_wording());
    }
    for i in 0..e.test_cases.len() {
        let case = &e.test_cases[i];
        if !e.missing.contains(&case.uuid) {
            continue;
        }
        let reimplemented = e.reimplemented(case).map(|r| r.uuid.clone());
        let decision = match mode {
            TestsMode::Include if reimplemented.is_some() => Decision::Replace,
            TestsMode::Include => Decision::Include,
            TestsMode::Exclude => Decision::Exclude,
            TestsMode::Choose => choose(&e, case)?,
        };
        let uuid = case.uuid.clone();
        match decision {
            Decision::Include => {
                e.missing.remove(&uuid);
                e.included.insert(uuid);
            }
            Decision::Replace => {
                e.missing.remove(&uuid);
                e.included.insert(uuid);
                if let Some(r) = reimplemented {
                    e.included.remove(&r);
                    e.excluded.insert(r);
                }
            }
            Decision::Exclude => {
                e.missing.remove(&uuid);
                e.excluded.insert(uuid);
            }
            Decision::Skip => (),
        }
    }
    let path = tests_path(ctx, &e.slug);
    crate::fs::write(&path, to_toml(&e, &path)?)?;
    Ok(e.missing.is_empty())
}

/// Checks the `tests.toml` files of the Practice Exercises, and updates them
/// if `--update` was passed. Returns true if no test cases are missing and no
/// descriptions are changed afterwards.
pub(super) fn check_or_update(ctx: &Context) -> Result<bool> {
    let exercises = find_exercises(ctx)?;
    if !ctx.opts.update {
        return Ok(check(&exercises));
    }
    let mut synced = true;
    for e in exercises {
        if e.test_cases.is_empty() {
            log::detailed!("[skip] {} does not have canonical data", e.slug);
        } else if e.is_synced() {
            log::detailed!("[skip] {} tests are up to date", e.slug);
        } else if !update_exercise(ctx, e)? {
            synced = false;
        }
    }
    Ok(synced)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn tests_toml_files() {
        let (dir, _guard) = crate::test_support::repo(
            "nim",
            ".test_nim_track_repo",
            "736245965db724cafc5ec8e9dcae83c850b7c5a8",
        );
        let dir = Path::new(&dir);
        let tests_path = |slug| dir.join(format!("exercises/practice/{slug}/.meta/tests.toml"));
        let tests = parse_tests_toml(&tests_path("hello-world")).unwrap();
        assert_eq!(
            tests.included,
            HashSet::from(["af9ffe10-dc13-42d8-a742-e7bdafac449d".to_string()])
        );
        assert!(tests.excluded.is_empty());
        let tests = parse_tests_toml(&tests_path("two-fer")).unwrap();
        let expected = [
            "1cf3e15a-a3d7-4a87-aeb3-ba1b43bc8dce",
            "3549048d-1a6e-4653-9a79-b0bda163e8d5",
            "b4c6dbb8-b4fb-42c2-bafd-10785abe7709",
        ];
        assert_eq!(
            tests.included,
            expected.iter().map(|s| s.to_string()).collect()
        );
        assert!(tests.excluded.is_empty());
    }

    #[test]
    fn floats() {
        let cases = [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (0.1, "0.1"),
            (1e16, "10000000000000000.0"),
            (1e17, "1e+17"),
            (1.2345678901234568e17, "1.2345678901234568e+17"),
            (1.5e-5, "0.000015"),
            (1e-7, "0.0000001"),
            (1e-8, "1e-8"),
            (1.234e-10, "1.234e-10"),
            (9.223372036854776e18, "9.223372036854776e+18"),
            (5e-324, "5e-324"),
            (123.456e5, "12345600.0"),
        ];
        for (x, expected) in cases {
            assert_eq!(format_float(x), expected);
        }
    }
}
