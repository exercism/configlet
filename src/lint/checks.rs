//! The checks of JSON values. Each check prints an error for every problem
//! it finds, and returns true if it found none.

use super::FileLinter;
use crate::fs::normalize;
use serde_json::Value;
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::path::{MAIN_SEPARATOR, Path, is_separator};

pub const JSON_ROOT: &str = "the top-level JSON element";

/// Returns `s` quoted for an error message.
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

/// Returns `context.key` (or `key`) quoted for an error message.
fn format(context: &str, key: &str) -> String {
    q(&join_with_dot(context, key))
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

/// Returns the names of the `%{...}` placeholders in `s`. A placeholder
/// without a closing `}` is ignored.
pub fn extract_placeholders(s: &str) -> Vec<&str> {
    let mut result = vec![];
    let mut rest = s;
    while let Some(start) = rest.find("%{") {
        rest = &rest[start + 2..];
        let Some(end) = rest.find('}') else { break };
        result.push(&rest[..end]);
        rest = &rest[end + 1..];
    }
    result
}

pub fn is_files_pattern(s: &str) -> bool {
    const PLACEHOLDERS: [&str; 4] = ["kebab_slug", "snake_slug", "camel_slug", "pascal_slug"];
    !is_empty_or_whitespace(s)
        && extract_placeholders(s)
            .iter()
            .all(|ph| PLACEHOLDERS.contains(ph))
}

fn is_url_like(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://") || s.starts_with("www")
}

/// The allowed values of a string, and how to list them in an error message.
#[derive(Clone, Copy)]
pub struct Allowed {
    pub values: &'static [&'static str],
    pub description: &'static str,
}

/// What a string value must look like, apart from being non-empty.
#[derive(Clone, Copy)]
pub enum Format {
    Any,
    OneOf(Allowed),
    Url,
    Kebab,
    /// A version 4 UUID that is unique on the track.
    Uuid,
    FilesPattern,
    /// An analyzer tag, like "construct:if".
    AnalyzerTag,
}

/// The rules for a string, or an array of strings.
#[derive(Clone, Copy)]
pub struct Check {
    required: bool,
    format: Format,
    max_len: usize,
    /// For an array: whether its values must be unique.
    unique: bool,
    /// For an array: the allowed range of its length.
    len: (usize, usize),
    annotation: &'static str,
}

impl Check {
    pub const fn required() -> Self {
        Check {
            required: true,
            format: Format::Any,
            max_len: usize::MAX,
            unique: false,
            len: (1, usize::MAX),
            annotation: "",
        }
    }

    pub const fn optional() -> Self {
        Check {
            required: false,
            ..Check::required()
        }
    }

    pub const fn format(self, format: Format) -> Self {
        Check { format, ..self }
    }

    pub const fn max_len(self, max_len: usize) -> Self {
        Check { max_len, ..self }
    }

    pub const fn unique(self) -> Self {
        Check {
            unique: true,
            ..self
        }
    }

    pub const fn len(self, min: usize, max: usize) -> Self {
        Check {
            len: (min, max),
            ..self
        }
    }

    pub const fn annotation(self, annotation: &'static str) -> Self {
        Check { annotation, ..self }
    }
}

fn length_requirement((min, max): (usize, usize)) -> String {
    if min == max {
        format!("of exactly {min}")
    } else {
        format!(
            "between {min} and {} (inclusive)",
            max.min(i64::MAX as usize)
        )
    }
}

impl FileLinter<'_> {
    /// Returns true if `data` has `key`. Otherwise prints an error if the
    /// key is required.
    fn has_key(&mut self, data: &Value, key: &str, context: &str, check: Check) -> bool {
        if data.get(key).is_some() {
            return true;
        }
        if check.required {
            let msg = format!("The {} key is missing", format(context, key));
            self.fail_with(&msg, check.annotation);
        }
        false
    }

    pub fn is_object(&mut self, data: &Value, key: &str) -> bool {
        data.is_object() || self.fail(&format!("The value of {} is not an object", q(key)))
    }

    /// Returns true if `data[key]` is an object, or if `key` is missing and
    /// not required.
    pub fn has_object(&mut self, data: &Value, key: &str, required: bool) -> bool {
        let check = if required {
            Check::required()
        } else {
            Check::optional()
        };
        match self.has_key(data, key, "", check) {
            true => self.is_object(&data[key], key),
            false => !required,
        }
    }

    fn has_valid_length(&mut self, s: &str, key: &str, context: &str, check: &Check) -> bool {
        if s.len() <= check.max_len {
            return true;
        }
        let len = s.chars().count();
        if len <= check.max_len {
            return true;
        }
        let start: String = s.chars().take(25).collect();
        let msg = format!(
            "The value of {} that starts with {}... is {len} characters, but it must not exceed {} characters",
            format(context, key),
            q(&start),
            check.max_len
        );
        self.fail_with(&msg, check.annotation)
    }

    fn is_analyzer_tag(&mut self, s: &str, context: &str, annotation: &str) -> bool {
        let tag = format(context, s);
        let Some((category, value)) = s
            .split_once(':')
            .filter(|(c, v)| !c.is_empty() && !v.is_empty())
        else {
            let msg =
                format!("The {tag} tag does not match the expected format: \"<category>:<value>\"");
            return self.fail_with(&msg, annotation);
        };
        let mut ok = true;
        if !["paradigm", "technique", "construct", "uses"].contains(&category) {
            let msg = format!(
                "The {tag} tag's category must be one of: `paradigm`, `technique`, `construct` or `uses`"
            );
            ok = self.fail_with(&msg, annotation);
        }
        if is_empty_or_whitespace(value) {
            let msg = format!("The {tag} tag's value is a whitespace-only string");
            ok = self.fail_with(&msg, annotation);
        }
        ok
    }

    /// Checks a string value (or a string in an array, if `in_array` is true).
    fn is_string(
        &mut self,
        data: &Value,
        key: &str,
        context: &str,
        check: &Check,
        in_array: bool,
    ) -> bool {
        let what = format(context, key);
        let annotation = check.annotation;
        // Returns the message for a value, or for a value in an array.
        let msg = |value: String, item: String| {
            if in_array {
                format!("The {what} array contains {item}")
            } else {
                format!("The value of {what} is {value}")
            }
        };
        let s = match data {
            Value::String(s) => s,
            Value::Null if !check.required => return true,
            Value::Null => {
                let msg = format!("The value of {what} is `null`, but it must be a string");
                return self.fail_with(&msg, annotation);
            }
            _ => {
                let v = q(&data.to_string());
                let msg = msg(
                    format!("{v}, but it must be a string"),
                    format!("a non-string: {v}"),
                );
                return self.fail_with(&msg, annotation);
            }
        };
        match check.format {
            Format::OneOf(allowed) => {
                if allowed.values.contains(&s.as_str()) {
                    return true;
                }
                let end = if allowed.values.len() < 6 {
                    allowed.description
                } else {
                    "the allowed values"
                };
                let msg = msg(
                    format!("{}, but it must be one of {end}", q(s)),
                    format!("{}, which is not one of {end}", q(s)),
                );
                return self.fail_with(&msg, annotation);
            }
            Format::Url => {
                let msg = format!(
                    "The {} value is {}, but it must be a valid URL",
                    q(key),
                    q(s)
                );
                return is_url_like(s) || self.fail_with(&msg, annotation);
            }
            _ => (),
        }
        if s.is_empty() {
            let msg = msg("a zero-length string".into(), "a zero-length string".into());
            return self.fail_with(&msg, annotation);
        }
        if is_empty_or_whitespace(s) {
            let msg = msg(
                "a whitespace-only string".into(),
                "a whitespace-only string".into(),
            );
            return self.fail_with(&msg, annotation);
        }
        let ok = match check.format {
            Format::Kebab if !is_kebab_case(s) => {
                let msg = if in_array {
                    format!(
                        "The {what} array contains {}, but every value must be lowercase and kebab-case",
                        q(s)
                    )
                } else {
                    format!(
                        "The {what} value is {}, but it must be a lowercase and kebab-case string",
                        q(s)
                    )
                };
                self.fail_with(&msg, annotation)
            }
            Format::Uuid => {
                let mut ok = true;
                if !self.linter.seen_uuids.insert(s.clone()) {
                    let msg = format!(
                        "A {what} value is {}, which is not unique on the track",
                        q(s)
                    );
                    ok = self.fail_with(&msg, annotation);
                }
                if !is_uuid_v4(s) {
                    let msg = format!(
                        "A {what} value is {}, which is not a lowercased version 4 UUID",
                        q(s)
                    );
                    ok = self.fail_with(&msg, annotation);
                }
                ok
            }
            Format::FilesPattern if !is_files_pattern(s) => {
                let msg = format!(
                    "A {what} value is {}, which is not a valid file pattern. Allowed placeholders are: \
                     %{{snake_slug}}, %{{kebab_slug}}, %{{camel_slug}}, and %{{pascal_slug}}",
                    q(s)
                );
                self.fail_with(&msg, annotation)
            }
            Format::FilesPattern if s.contains("%{") && !s.contains('}') => {
                let msg = format!(
                    "A {what} value is {}, which contains a possible malformed placeholder. \
                     It contains `%{{` but not the terminating `}}` character:",
                    q(s)
                );
                let path = self.path.display().to_string();
                self.warn(&msg, &path);
                true
            }
            Format::AnalyzerTag => self.is_analyzer_tag(s, context, annotation),
            _ => true,
        };
        self.has_valid_length(s, key, context, check) && ok
    }

    /// Returns true if `data[key]` is a valid string, or if `key` is missing
    /// and not required.
    pub fn has_string(&mut self, data: &Value, key: &str, context: &str, check: Check) -> bool {
        match self.has_key(data, key, context, check) {
            true => self.is_string(&data[key], key, context, &check, false),
            false => !check.required,
        }
    }

    /// Returns true if `data` is an array (with an allowed length) of valid
    /// strings, or an empty array that is not required.
    fn is_array_of_strings(&mut self, data: &Value, context: &str, check: &Check) -> bool {
        let item_check = Check {
            max_len: usize::MAX,
            format: match check.format {
                Format::Uuid | Format::Url => Format::Any,
                f => f,
            },
            ..*check
        };
        if data.as_array().is_some_and(Vec::is_empty) && check.required && check.len.0 > 0 {
            let msg = format!("The {} array is empty", q(context));
            return self.fail_with(&msg, check.annotation);
        }
        let mut seen = HashSet::new();
        self.is_array(data, context, *check, |f, item, _| {
            if !f.is_string(item, context, "", &item_check, true) {
                return false;
            }
            let s = item.as_str().unwrap_or_default();
            if check.unique && !seen.insert(s.to_string()) {
                let msg = format!(
                    "The {} array contains duplicate {} values",
                    q(context),
                    q(s)
                );
                return f.fail_with(&msg, check.annotation);
            }
            true
        })
    }

    /// Returns true if `data[key]` is a valid array of strings, or if `key`
    /// is missing and not required.
    pub fn has_strings(&mut self, data: &Value, key: &str, context: &str, check: Check) -> bool {
        match self.has_key(data, key, context, check) {
            true => self.is_array_of_strings(&data[key], &join_with_dot(context, key), &check),
            false => !check.required,
        }
    }

    /// Returns true if `data[key]` is an array of paths (relative to `dir`)
    /// of existing files, or if `key` is missing and not required.
    pub fn has_files(
        &mut self,
        data: &Value,
        key: &str,
        context: &str,
        dir: &Path,
        required: bool,
    ) -> bool {
        let check = if required {
            Check::required()
        } else {
            Check::optional()
        };
        if !self.has_key(data, key, context, check) {
            return !required;
        }
        if !self.has_strings(data, key, context, Check::required()) {
            return false;
        }
        let mut ok = true;
        let mut seen = HashSet::new();
        for item in data[key].as_array().into_iter().flatten() {
            let relative = item.as_str().unwrap_or_default();
            let absolute = normalize(dir.join(relative.trim_start_matches(is_separator)));
            if !absolute.is_file() {
                let mut absolute = absolute.display().to_string();
                if relative.ends_with(is_separator) {
                    absolute.push(MAIN_SEPARATOR);
                }
                let msg = format!(
                    "The {} array contains value {} but {} could not be found",
                    q(context),
                    q(relative),
                    q(&absolute)
                );
                ok = self.fail(&msg);
            } else if !seen.insert(relative) {
                let msg = format!(
                    "The {} array contains duplicate {} values",
                    q(context),
                    q(relative)
                );
                ok = self.fail(&msg);
            }
        }
        ok
    }

    /// Returns true if `data` is an array (with an allowed length) for which
    /// `item_check` returns true for each item, or an empty array that is not
    /// required. Checks every item, even after one fails.
    pub fn is_array(
        &mut self,
        data: &Value,
        context: &str,
        check: Check,
        mut item_check: impl FnMut(&mut Self, &Value, &str) -> bool,
    ) -> bool {
        let fail = |f: &mut Self, msg: String| f.fail_with(&msg, check.annotation);
        let (min, max) = check.len;
        match data {
            Value::Array(items) if items.is_empty() => {
                !check.required || min == 0 || fail(self, format!("Array is empty: {}", q(context)))
            }
            Value::Array(items) if items.len() < min || items.len() > max => {
                let msg = format!(
                    "The {} array has length {}, but it must have length {}",
                    q(context),
                    items.len(),
                    length_requirement(check.len)
                );
                fail(self, msg)
            }
            Value::Array(items) => {
                let errors = self.linter.errors;
                for item in items {
                    item_check(self, item, context);
                }
                self.linter.errors == errors
            }
            Value::Null if check.required => {
                let msg = format!(
                    "The value of {} is `null`, but it must be an array",
                    q(context)
                );
                fail(self, msg)
            }
            Value::Null => true,
            _ => {
                let msg = format!("The value of {} is not an array", q(context));
                fail(self, msg)
            }
        }
    }

    /// Returns true if `data[key]` is a valid array, or if `key` is missing
    /// and not required.
    pub fn has_array(
        &mut self,
        data: &Value,
        key: &str,
        context: &str,
        check: Check,
        item_check: impl FnMut(&mut Self, &Value, &str) -> bool,
    ) -> bool {
        match self.has_key(data, key, context, check) {
            true => self.is_array(&data[key], &join_with_dot(context, key), check, item_check),
            false => !check.required,
        }
    }

    pub fn has_boolean(&mut self, data: &Value, key: &str, context: &str, required: bool) -> bool {
        let check = if required {
            Check::required()
        } else {
            Check::optional()
        };
        if !self.has_key(data, key, context, check) {
            return !required;
        }
        let what = format(context, key);
        match &data[key] {
            Value::Bool(_) => true,
            Value::Null if !required => true,
            Value::Null => self.fail(&format!(
                "The value of {what} is `null`, but it must be a bool"
            )),
            v => self.fail(&format!(
                "The value of {what} is {}, but it must be a bool",
                q(&v.to_string())
            )),
        }
    }

    pub fn has_integer(
        &mut self,
        data: &Value,
        key: &str,
        context: &str,
        allowed: RangeInclusive<i64>,
    ) -> bool {
        if !self.has_key(data, key, context, Check::required()) {
            return false;
        }
        let what = format(context, key);
        let msg = match &data[key] {
            v if v.as_i64().is_some_and(|n| allowed.contains(&n)) => return true,
            Value::Number(n) if n.is_i64() => {
                let end = if allowed.start() == allowed.end() {
                    allowed.start().to_string()
                } else {
                    format!(
                        "between {} and {} (inclusive)",
                        allowed.start(),
                        allowed.end()
                    )
                };
                format!("The value of {what} is {n}, but it must be {end}")
            }
            Value::Null => format!("The value of {what} is `null`, but it must be an integer"),
            v => format!(
                "The value of {what} is {}, but it must be an integer",
                q(&v.to_string())
            ),
        };
        self.fail(&msg)
    }

    /// Checks the optional `tags` object of a concept or an approach.
    pub fn has_valid_analyzer_tags(&mut self, data: &Value) -> bool {
        let Some(tags) = data.get("tags") else {
            return true;
        };
        if !self.has_object(data, "tags", true) {
            return false;
        }
        let check = Check::optional().unique().format(Format::AnalyzerTag);
        let checks = ["all", "any", "not"].map(|key| self.has_strings(tags, key, "", check));
        if !checks.iter().all(|&ok| ok) {
            return false;
        }
        let count = |key| tags.get(key).and_then(Value::as_array).map_or(0, Vec::len);
        count("all") + count("any") > 0
            || self.fail(
                "There must be at least one element in the `all` or `any` fields in the `tags` object",
            )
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
