//! Checks of JSON values, which print an error message for each problem.

use crate::log::{self, COLOR_STDOUT, RED, YELLOW, colored};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::Mutex;

pub const JSON_ROOT: &str = "the top-level JSON element";

/// Prints a lint error with `description` and `path`, and the optional
/// `annotation`.
pub fn print_error(description: &str, path: &str, annotation: &str) {
    let prefix = format!("{description}:");
    println!("{}", colored(&prefix, RED, *COLOR_STDOUT));
    println!("{path}");
    if !annotation.is_empty() {
        if *COLOR_STDOUT {
            println!("{}", colored(annotation, YELLOW, true));
        } else {
            println!("{prefix}{annotation}");
        }
    }
    println!();
}

pub fn q(s: &str) -> String {
    if s.is_empty() {
        "the empty string".into()
    } else if s == JSON_ROOT {
        s.into()
    } else {
        format!("`{s}`")
    }
}

fn join_with_dot(context: &str, key: &str) -> String {
    if context.is_empty() {
        key.into()
    } else {
        format!("{context}.{key}")
    }
}

/// Returns `context.key` (or `key`) in backticks.
fn format(context: &str, key: &str) -> String {
    q(&join_with_dot(context, key))
}

/// Runs every check (so that each one prints its problems), and returns true
/// if they all pass.
pub fn all_checks(checks: impl IntoIterator<Item = bool>) -> bool {
    checks.into_iter().fold(true, |all, ok| all & ok)
}

pub fn is_empty_or_whitespace(s: &str) -> bool {
    s.bytes()
        .all(|c| matches!(c, b' ' | b'\t' | b'\x0b' | b'\r' | b'\n' | b'\x0c'))
}

/// Returns true if `s` matches `^[a-z0-9]+(?:-[a-z0-9]+)*$`.
pub fn is_kebab_case(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|part| {
            !part.is_empty() && part.bytes().all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9'))
        })
}

/// Returns true if `s` is a lowercase version 4 UUID, in the canonical form.
pub fn is_uuid_v4(s: &str) -> bool {
    let b = s.as_bytes();
    let hex = |c: &u8| matches!(c, b'0'..=b'9' | b'a'..=b'f');
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => *c == b'-',
            14 => *c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => hex(c),
        })
}

/// Returns the names of the `%{...}` placeholders in `s`.
pub fn extract_placeholders(s: &str) -> Vec<String> {
    let b = s.as_bytes();
    let mut result = vec![];
    let mut i = 0;
    let mut in_placeholder = false;
    let mut ph = vec![];
    while i < b.len() {
        if !in_placeholder {
            if b[i] == b'%' && b.get(i + 1) == Some(&b'{') {
                in_placeholder = true;
                i += 1;
            }
        } else if b[i] == b'}' {
            result.push(String::from_utf8_lossy(&ph).into_owned());
            ph.clear();
            in_placeholder = false;
        } else {
            ph.push(b[i]);
        }
        i += 1;
    }
    result
}

const FILES_PLACEHOLDERS: [&str; 4] = ["kebab_slug", "snake_slug", "camel_slug", "pascal_slug"];

pub fn is_files_pattern(s: &str) -> bool {
    !is_empty_or_whitespace(s)
        && extract_placeholders(s)
            .iter()
            .all(|ph| FILES_PLACEHOLDERS.contains(&ph.as_str()))
}

fn is_url_like(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://") || s.starts_with("www")
}

static SEEN_UUIDS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Returns true if `uuid` has already been seen on the track.
fn is_seen_uuid(uuid: &str) -> bool {
    let mut seen = SEEN_UUIDS.lock().unwrap();
    !seen
        .get_or_insert_with(HashSet::new)
        .insert(uuid.to_string())
}

/// The allowed values of a string, and how to list them in an error message.
#[derive(Clone, Copy)]
pub struct Allowed {
    pub values: &'static [&'static str],
    pub description: &'static str,
}

/// The options for checking a string, or an array of strings.
#[derive(Clone, Copy)]
pub struct Check {
    pub required: bool,
    pub allowed: Option<Allowed>,
    pub url: bool,
    pub max_len: usize,
    pub kebab: bool,
    pub uuid: bool,
    pub files_pattern: bool,
    pub analyzer_tag: bool,
    /// For an array: whether its values must be unique.
    pub unique: bool,
    /// For an array: the allowed range of its length.
    pub len: (usize, usize),
    pub annotation: &'static str,
}

impl Default for Check {
    fn default() -> Self {
        Check {
            required: true,
            allowed: None,
            url: false,
            max_len: usize::MAX,
            kebab: false,
            uuid: false,
            files_pattern: false,
            analyzer_tag: false,
            unique: false,
            len: (1, usize::MAX),
            annotation: "",
        }
    }
}

/// Returns true if `data` has `key`. Otherwise prints an error if the key is
/// required.
fn has_key(
    data: &Value,
    key: &str,
    path: &str,
    context: &str,
    required: bool,
    annotation: &str,
) -> bool {
    if data.get(key).is_some() {
        return true;
    }
    if required {
        print_error(
            &format!("The {} key is missing", format(context, key)),
            path,
            annotation,
        );
    }
    false
}

pub fn is_object(data: &Value, key: &str, path: &str, context: &str, annotation: &str) -> bool {
    if matches!(data, Value::Object(_)) {
        return true;
    }
    print_error(
        &format!("The value of {} is not an object", format(context, key)),
        path,
        annotation,
    );
    false
}

/// Returns true if `data[key]` is an object, or if `key` is missing and not required.
pub fn has_object(data: &Value, key: &str, path: &str, context: &str, required: bool) -> bool {
    if has_key(data, key, path, context, required, "") {
        is_object(data.get(key).unwrap(), key, path, "", "")
    } else {
        !required
    }
}

fn has_valid_rune_length(s: &str, key: &str, path: &str, context: &str, check: &Check) -> bool {
    if s.len() <= check.max_len {
        return true;
    }
    let len = s.chars().count();
    if len <= check.max_len {
        return true;
    }
    let truncated: String = s.chars().take(25).collect();
    let msg = format!(
        "The value of {} that starts with {}... is {len} characters, but it must not exceed {} characters",
        format(context, key),
        q(&truncated),
        check.max_len
    );
    print_error(&msg, path, check.annotation);
    false
}

fn has_valid_analyzer_tag(s: &str, path: &str, context: &str, annotation: &str) -> bool {
    let Some((category, value)) = s
        .split_once(':')
        .filter(|(c, v)| !c.is_empty() && !v.is_empty())
    else {
        let msg = format!(
            "The {} tag does not match the expected format: \"<category>:<value>\"",
            format(context, s)
        );
        print_error(&msg, path, annotation);
        return false;
    };
    let mut ok = true;
    if !["paradigm", "technique", "construct", "uses"].contains(&category) {
        let msg = format!(
            "The {} tag's category must be one of: `paradigm`, `technique`, `construct` or `uses`",
            format(context, s)
        );
        print_error(&msg, path, annotation);
        ok = false;
    }
    if is_empty_or_whitespace(value) {
        let msg = format!(
            "The {} tag's value is a whitespace-only string",
            format(context, s)
        );
        print_error(&msg, path, annotation);
        ok = false;
    }
    ok
}

/// Checks a string value (or a string in an array, if `in_array` is true).
fn is_string(
    data: &Value,
    key: &str,
    path: &str,
    context: &str,
    check: &Check,
    in_array: bool,
) -> bool {
    let what = format(context, key);
    let annotation = check.annotation;
    let fail = |msg: String| {
        print_error(&msg, path, annotation);
        false
    };
    let s = match data {
        Value::String(s) => s,
        Value::Null if !check.required => return true,
        Value::Null => {
            return fail(format!(
                "The value of {what} is `null`, but it must be a string"
            ));
        }
        _ if in_array => {
            return fail(format!(
                "The {what} array contains a non-string: {}",
                q(&data.to_string())
            ));
        }
        _ => {
            return fail(format!(
                "The value of {what} is {}, but it must be a string",
                q(&data.to_string())
            ));
        }
    };
    if let Some(allowed) = check.allowed {
        if allowed.values.contains(&s.as_str()) {
            return true;
        }
        let end = if allowed.values.len() < 6 {
            allowed.description
        } else {
            "the allowed values"
        };
        return if in_array {
            fail(format!(
                "The {what} array contains {}, which is not one of {end}",
                q(s)
            ))
        } else {
            fail(format!(
                "The value of {what} is {}, but it must be one of {end}",
                q(s)
            ))
        };
    }
    if check.url {
        return is_url_like(s)
            || fail(format!(
                "The {} value is {}, but it must be a valid URL",
                q(key),
                q(s)
            ));
    }
    if s.is_empty() {
        return if in_array {
            fail(format!("The {what} array contains a zero-length string"))
        } else {
            fail(format!("The value of {what} is a zero-length string"))
        };
    }
    if is_empty_or_whitespace(s) {
        return if in_array {
            fail(format!(
                "The {what} array contains a whitespace-only string"
            ))
        } else {
            fail(format!("The value of {what} is a whitespace-only string"))
        };
    }
    let mut ok = true;
    if check.kebab {
        if !is_kebab_case(s) {
            ok = if in_array {
                fail(format!(
                    "The {what} array contains {}, but every value must be lowercase and kebab-case",
                    q(s)
                ))
            } else {
                fail(format!(
                    "The {what} value is {}, but it must be a lowercase and kebab-case string",
                    q(s)
                ))
            };
        }
    } else if check.uuid {
        if is_seen_uuid(s) {
            ok = fail(format!(
                "A {what} value is {}, which is not unique on the track",
                q(s)
            ));
        }
        if !is_uuid_v4(s) {
            ok = fail(format!(
                "A {what} value is {}, which is not a lowercased version 4 UUID",
                q(s)
            ));
        }
    } else if check.files_pattern {
        if !is_files_pattern(s) {
            ok = fail(format!(
                "A {what} value is {}, which is not a valid file pattern. Allowed placeholders are: \
                 %{{snake_slug}}, %{{kebab_slug}}, %{{camel_slug}}, and %{{pascal_slug}}",
                q(s)
            ));
        } else if s.contains("%{") && !s.contains('}') {
            let msg = format!(
                "A {what} value is {}, which contains a possible malformed placeholder. \
                 It contains `%{{` but not the terminating `}}` character",
                q(s)
            );
            log::warn(&format!("{msg}:"), path, true);
        }
    } else if check.analyzer_tag && !has_valid_analyzer_tag(s, path, context, annotation) {
        ok = false;
    }
    has_valid_rune_length(s, key, path, context, check) && ok
}

/// Returns true if `data[key]` is a valid string, or if `key` is missing and
/// not required.
pub fn has_string(data: &Value, key: &str, path: &str, context: &str, check: Check) -> bool {
    if has_key(data, key, path, context, check.required, check.annotation) {
        is_string(data.get(key).unwrap(), key, path, context, &check, false)
    } else {
        !check.required
    }
}

fn length_requirement(len: (usize, usize)) -> String {
    if len.0 == len.1 {
        format!("of exactly {}", len.0)
    } else {
        format!(
            "between {} and {} (inclusive)",
            len.0,
            len.1.min(i64::MAX as usize)
        )
    }
}

/// Returns true if `data` is an array (with an allowed length) of valid
/// strings, or an empty array that is not required.
pub fn is_array_of_strings(data: &Value, context: &str, path: &str, check: &Check) -> bool {
    let fail = |msg: String| {
        print_error(&msg, path, check.annotation);
        false
    };
    match data {
        Value::Array(items) if items.is_empty() => {
            if check.required && check.len.0 > 0 {
                return fail(format!("The {} array is empty", q(context)));
            }
            true
        }
        Value::Array(items) if items.len() < check.len.0 || items.len() > check.len.1 => {
            fail(format!(
                "The {} array has length {}, but it must have length {}",
                q(context),
                items.len(),
                length_requirement(check.len)
            ))
        }
        Value::Array(items) => {
            let mut ok = true;
            let mut seen = HashSet::new();
            let item_check = Check {
                max_len: usize::MAX,
                uuid: false,
                url: false,
                ..*check
            };
            for item in items {
                if !is_string(item, context, path, "", &item_check, true) {
                    ok = false;
                } else if check.unique && !seen.insert(item.as_str().unwrap_or_default()) {
                    ok = fail(format!(
                        "The {} array contains duplicate {} values",
                        q(context),
                        q(item.as_str().unwrap_or_default())
                    ));
                }
            }
            ok
        }
        Value::Null if check.required => fail(format!(
            "The value of {} is `null`, but it must be an array",
            q(context)
        )),
        Value::Null => true,
        _ => fail(format!("The value of {} is not an array", q(context))),
    }
}

/// Returns true if `data[key]` is a valid array of strings, or if `key` is
/// missing and not required.
pub fn has_array_of_strings(
    data: &Value,
    key: &str,
    path: &str,
    context: &str,
    check: Check,
) -> bool {
    if has_key(data, key, path, context, check.required, check.annotation) {
        is_array_of_strings(
            data.get(key).unwrap(),
            &join_with_dot(context, key),
            path,
            &check,
        )
    } else {
        !check.required
    }
}

/// Returns true if `data[key]` is an array of paths (relative to `dir`) of
/// existing files, or if `key` is missing and not required.
pub fn has_array_of_files(
    data: &Value,
    key: &str,
    path: &str,
    context: &str,
    dir: &str,
    required: bool,
) -> bool {
    if !has_key(data, key, path, context, required, "") {
        return !required;
    }
    if !has_array_of_strings(data, key, path, context, Check::default()) {
        return false;
    }
    let mut ok = true;
    let mut seen = HashSet::new();
    for item in data.get(key).and_then(Value::as_array).unwrap() {
        let relative = item.as_str().unwrap_or_default();
        let absolute = crate::path::join(dir, relative);
        if !crate::path::file_exists(&absolute) {
            let msg = format!(
                "The {} array contains value {} but {} could not be found",
                q(context),
                q(relative),
                q(&absolute)
            );
            print_error(&msg, path, "");
            ok = false;
        } else if !seen.insert(relative) {
            print_error(
                &format!(
                    "The {} array contains duplicate {} values",
                    q(context),
                    q(relative)
                ),
                path,
                "",
            );
            ok = false;
        }
    }
    ok
}

pub type ItemCheck = fn(&Value, &str, &str) -> bool;

/// Returns true if `data` is an array (with an allowed length) for which
/// `item_check` returns true for each item, or an empty array that is not
/// required.
pub fn is_array_of(
    data: &Value,
    context: &str,
    path: &str,
    item_check: ItemCheck,
    required: bool,
    len: (usize, usize),
    annotation: &str,
) -> bool {
    let fail = |msg: String| {
        print_error(&msg, path, annotation);
        false
    };
    match data {
        Value::Array(items) if items.is_empty() => {
            if required && len.0 > 0 {
                return fail(format!("Array is empty: {}", q(context)));
            }
            true
        }
        Value::Array(items) if items.len() < len.0 || items.len() > len.1 => fail(format!(
            "The {} array has length {}, but it must have length {}",
            q(context),
            items.len(),
            length_requirement(len)
        )),
        Value::Array(items) => all_checks(items.iter().map(|item| item_check(item, context, path))),
        Value::Null if required => fail(format!(
            "The value of {} is `null`, but it must be an array",
            q(context)
        )),
        Value::Null => true,
        _ => fail(format!("The value of {} is not an array", q(context))),
    }
}

/// Returns true if `data[key]` is a valid array, or if `key` is missing and
/// not required.
#[allow(clippy::too_many_arguments)]
pub fn has_array_of(
    data: &Value,
    key: &str,
    path: &str,
    item_check: ItemCheck,
    context: &str,
    required: bool,
    len: (usize, usize),
    annotation: &str,
) -> bool {
    if has_key(data, key, path, context, required, annotation) {
        is_array_of(
            data.get(key).unwrap(),
            &join_with_dot(context, key),
            path,
            item_check,
            required,
            len,
            annotation,
        )
    } else {
        !required
    }
}

pub fn has_boolean(data: &Value, key: &str, path: &str, context: &str, required: bool) -> bool {
    if !has_key(data, key, path, context, required, "") {
        return !required;
    }
    let what = format(context, key);
    match data.get(key).unwrap() {
        Value::Bool(_) => true,
        Value::Null if !required => true,
        Value::Null => {
            print_error(
                &format!("The value of {what} is `null`, but it must be a bool"),
                path,
                "",
            );
            false
        }
        v => {
            print_error(
                &format!(
                    "The value of {what} is {}, but it must be a bool",
                    q(&v.to_string())
                ),
                path,
                "",
            );
            false
        }
    }
}

pub fn has_integer(
    data: &Value,
    key: &str,
    path: &str,
    context: &str,
    required: bool,
    allowed: (i64, i64),
) -> bool {
    if !has_key(data, key, path, context, required, "") {
        return !required;
    }
    let what = format(context, key);
    let msg = match data.get(key).unwrap() {
        v if v
            .as_i64()
            .is_some_and(|n| (allowed.0..=allowed.1).contains(&n)) =>
        {
            return true;
        }
        Value::Number(n) if n.is_i64() => {
            let end = if allowed.0 == allowed.1 {
                allowed.0.to_string()
            } else {
                format!("between {} and {} (inclusive)", allowed.0, allowed.1)
            };
            format!("The value of {what} is {n}, but it must be {end}")
        }
        Value::Null if !required => return true,
        Value::Null => format!("The value of {what} is `null`, but it must be an integer"),
        v => format!(
            "The value of {what} is {}, but it must be an integer",
            q(&v.to_string())
        ),
    };
    print_error(&msg, path, "");
    false
}

/// Checks the optional `tags` object of a concept or an approach.
pub fn has_valid_analyzer_tags(data: &Value, path: &str) -> bool {
    let Some(tags) = data.get("tags") else {
        return true;
    };
    if !has_object(data, "tags", path, "", true) {
        return false;
    }
    let check = Check {
        required: false,
        unique: true,
        analyzer_tag: true,
        ..Check::default()
    };
    let keys = ["all", "any", "not"];
    if !all_checks(keys.map(|key| has_array_of_strings(tags, key, path, "", check))) {
        return false;
    }
    let count = |key| tags.get(key).and_then(Value::as_array).map_or(0, Vec::len);
    if count("all") + count("any") == 0 {
        print_error(
            "There must be at least one element in the `all` or `any` fields in the `tags` object",
            path,
            "",
        );
        return false;
    }
    true
}

/// Returns true if every file in `files` exists in `dir`.
pub fn dir_contains(dir: &str, files: &[&str]) -> bool {
    if !crate::path::dir_exists(dir) {
        print_error("Missing directory", dir, "");
        return false;
    }
    let mut ok = true;
    for file in files {
        let path = crate::path::join(dir, file);
        if !crate::path::file_exists(&path) {
            print_error("Missing file", &path, "");
            ok = false;
        }
    }
    ok
}

/// Returns true if every file in `files` exists in every subdirectory of `dir`.
pub fn subdirs_contain(dir: &str, files: &[&str]) -> bool {
    let mut ok = true;
    for subdir in crate::fs::sorted_subdirs(dir) {
        let subdir = crate::path::join(dir, &subdir);
        for file in files {
            let path = crate::path::join(&subdir, file);
            if !crate::path::file_exists(&path) {
                print_error("Missing file", &path, "");
                ok = false;
            }
        }
    }
    ok
}

/// Parses the JSON file at `path`, printing an error if it is missing, empty
/// or invalid.
pub fn parse_json_file(path: &str, allow_empty_array: bool) -> Option<Value> {
    if !crate::path::file_exists(path) {
        print_error("Missing file", path, "");
        return None;
    }
    let contents = crate::fs::read(path);
    if is_empty_or_whitespace(&contents) {
        let msg = if allow_empty_array {
            ", but must contain at least the empty array, `[]`"
        } else {
            ""
        };
        print_error(&format!("File is empty{msg}"), path, "");
        return None;
    }
    match serde_json::from_str(&contents) {
        Ok(v) => Some(v),
        Err(e) => {
            print_error("JSON parsing error", &format!("{path}: {e}"), "");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kebab_case() {
        let invalid = [
            "",
            " ",
            "-",
            "_",
            "--",
            "---",
            "a ",
            " a",
            "a-",
            "-a",
            "--a",
            "a--",
            "-a-",
            "a--b",
            "&",
            "&str",
            "hello!",
            "hello-world-",
            "-hello-world",
            "-hello-world-",
            "hello--world",
            "hello---world",
            "hello world",
            "hello World",
            "Hello world",
            "Hello World",
            "HELLO WORLD",
            "hello_world",
            "hello_World",
            "Hello_world",
            "Hello_World",
            "HELLO_WORLD",
            "hello-World",
            "Hello-world",
            "Hello-World",
            "HELLO-WORLD",
            "helloWorld",
            "Helloworld",
            "HelloWorld",
            "HELLOWORLD",
        ];
        for s in invalid {
            assert!(!is_kebab_case(s), "{s:?}");
        }
        let valid = [
            "a",
            "1",
            "123",
            "123-456",
            "hello-123",
            "123-hello",
            "hello",
            "hello-world",
            "hello-world-hello",
            "hello-world-hello-world",
        ];
        for s in valid {
            assert!(is_kebab_case(s), "{s:?}");
        }
    }

    const VALID_UUID: &str = "01234567-9012-4567-9012-456789012345";

    fn hyphen_and_hex_indices() -> (Vec<usize>, Vec<usize>) {
        (0..36).partition(|&i| VALID_UUID.as_bytes()[i] == b'-')
    }

    fn with_char(s: &str, i: usize, c: char) -> String {
        let mut b = s.as_bytes().to_vec();
        b[i] = c as u8;
        String::from_utf8(b).unwrap()
    }

    #[test]
    fn valid_uuids() {
        assert!(is_uuid_v4(VALID_UUID));
        assert!(is_uuid_v4("abcdefab-abcd-4bcd-abcd-abcdefabcdef"));
        for uuid in [
            "9a572704-80a0-4bf4-9aa6-97e4bf8133b4",
            "e6d19ba9-ba9c-4779-89d7-f6502c2a7e9c",
            "5d6af41f-45f8-4549-9a07-f496e39f1b53",
            "f9640d96-8794-49ab-8b27-9d2126ed8b5e",
            "07900fee-94d0-4c48-9969-ae4926f9842d",
            "aa023537-d021-4ee7-85ab-eae4a367ba62",
            "f21d1b67-3e10-4c29-9552-a881ef4401b8",
            "b6a419c1-0c51-46c2-91d5-707a847a46a9",
            "fe0bcef1-8f56-4a1e-a375-aeda6f8fb3bc",
            "418e92a8-ade5-4417-bc72-8e3709d1499c",
        ] {
            assert!(is_uuid_v4(uuid));
        }
    }

    #[test]
    fn invalid_uuids() {
        let (hyphens, hexes) = hyphen_and_hex_indices();
        assert!(!is_uuid_v4("00000000-0000-0000-0000-000000000000"));
        assert!(!is_uuid_v4("2ad51c8c-4a93-11eb-b378-0242ac130002"));
        assert!(!is_uuid_v4("01234567901245679012456789012345"));
        for &i in &hexes {
            assert!(!is_uuid_v4(&with_char(
                VALID_UUID,
                i,
                "ABCDEF".as_bytes()[i % 6] as char
            )));
            assert!(!is_uuid_v4(&with_char(VALID_UUID, i, '-')));
        }
        assert!(!is_uuid_v4(""));
        assert!(!is_uuid_v4(&VALID_UUID[..35]));
        assert!(!is_uuid_v4(&format!("{VALID_UUID}6")));
        assert!(!is_uuid_v4(&format!("{VALID_UUID}{VALID_UUID}")));
        let mut all_replaced = VALID_UUID.to_string();
        for &i in &hyphens {
            let digit = char::from(b'0' + (i % 10) as u8);
            all_replaced = with_char(&all_replaced, i, digit);
            assert!(!is_uuid_v4(&with_char(VALID_UUID, i, digit)));
            for &j in &hexes {
                assert!(!is_uuid_v4(&with_char(
                    &with_char(VALID_UUID, i, digit),
                    j,
                    '-'
                )));
            }
        }
        assert!(!is_uuid_v4(&all_replaced));
        for i in 0..36 {
            assert!(!is_uuid_v4(&with_char(
                VALID_UUID,
                i,
                char::from(b'g' + (i % 10) as u8)
            )));
        }
        for c in "0123456789abcdef".chars() {
            assert_eq!(is_uuid_v4(&with_char(VALID_UUID, 14, c)), c == '4');
            assert_eq!(
                is_uuid_v4(&with_char(VALID_UUID, 19, c)),
                "89ab".contains(c)
            );
        }
    }

    #[test]
    fn placeholders() {
        for s in [
            "",
            "foo",
            "foo%",
            "%foo",
            "{foo",
            "foo}",
            "%{foo",
            "%foo}",
            "{foo}",
            "%foo{bar",
            "%foo{bar}",
            "%}foo{",
            "{%foo}",
        ] {
            assert!(extract_placeholders(s).is_empty(), "{s:?}");
        }
        let one = [
            ("%{}", ""),
            ("%{f}", "f"),
            ("%{foo}", "foo"),
            ("prefix%{foo}", "foo"),
            ("%{foo}suffix", "foo"),
            ("prefix%{foo}suffix", "foo"),
            ("prefix%%{foo}suffix", "foo"),
            ("pre%fix%{foo}suffix", "foo"),
            ("pre%}fix%{foo}suffix", "foo"),
            ("prefix%{foo}s}uffix", "foo"),
        ];
        for (s, ph) in one {
            assert_eq!(extract_placeholders(s), vec![ph], "{s:?}");
        }
        assert_eq!(
            extract_placeholders("prefix%{foo}bar%{foo}suffix"),
            ["foo", "foo"]
        );
        assert_eq!(
            extract_placeholders("prefix%{foo}bar%{baz}suffix"),
            ["foo", "baz"]
        );
        assert_eq!(
            extract_placeholders("prefix%{foo}%{bar}%{baz}suffix"),
            ["foo", "bar", "baz"]
        );
    }

    #[test]
    fn files_patterns() {
        for s in [
            "",
            " ",
            "%{unknown_slug}suffix",
            "prefix%{unknown_slug}suffix",
            "prefix%{unknown_slug}",
            "%{unknown_slug}",
            "%{ssnake_slug}",
            "%{snake_slugg}",
            "somedir/%{snake_slug}/%{unknown_slug}.suffix",
        ] {
            assert!(!is_files_pattern(s), "{s:?}");
        }
        for s in [
            "somefile",
            "somefile.go",
            "%{kebab_slug}.js",
            "foo%{snake_slug}bar",
            "foobar%{camel_slug}",
            "%{pascal_slug}",
            "somedir/%{pascal_slug}",
            "somedir/%{pascal_slug}.suffix",
            "somedir/%{pascal_slug}/filename.suffix",
            "somedir/%{pascal_slug}/%{pascal_slug}.suffix",
            "somedir/%{pascal_slug}/%{snake_slug}.suffix",
            "%{pascal_slug}/filename.suffix",
        ] {
            assert!(is_files_pattern(s), "{s:?}");
        }
    }
}
