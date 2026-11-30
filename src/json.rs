//! A strict JSON parser and printer.
//!
//! `configlet lint` reports JSON parsing errors to the user, so this parser
//! produces the same error messages (with the same line and column numbers)
//! as the Nim implementation of configlet. It rejects trailing commas and
//! comments. Objects keep their keys in insertion order.

use std::fmt::{self, Write};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A number that does not fit in an `Int` or a `Float`.
    RawNumber(String),
    String(String),
    Array(Vec<Value>),
    Object(Object),
}

/// An object with keys in insertion order. Setting an existing key replaces
/// its value, but keeps its position.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Object(pub Vec<(String, Value)>);

impl Object {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn insert(&mut self, key: String, value: Value) {
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => *v = value,
            None => self.0.push((key, value)),
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(o) => o.get(key),
            _ => None,
        }
    }

    pub fn has_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Returns the string, or the empty string for any other kind of value.
    pub fn as_str(&self) -> &str {
        match self {
            Value::String(s) => s,
            _ => "",
        }
    }

    /// Returns the elements of an array, or nothing for any other kind of value.
    pub fn elems(&self) -> &[Value] {
        match self {
            Value::Array(a) => a,
            _ => &[],
        }
    }

    /// Returns the number of elements of an array or object (otherwise, 0).
    pub fn len(&self) -> usize {
        match self {
            Value::Array(a) => a.len(),
            Value::Object(o) => o.len(),
            _ => 0,
        }
    }

    pub fn pretty(&self) -> String {
        let mut s = String::new();
        self.write_pretty(&mut s, false, 0);
        s
    }

    fn write_pretty(&self, s: &mut String, in_array: bool, indent: usize) {
        if in_array {
            add_spaces(s, indent);
        }
        match self {
            Value::Object(o) if !o.is_empty() => {
                s.push_str("{\n");
                for (i, (k, v)) in o.0.iter().enumerate() {
                    if i > 0 {
                        s.push_str(",\n");
                    }
                    add_spaces(s, indent + 2);
                    escape_into(s, k);
                    s.push_str(": ");
                    v.write_pretty(s, false, indent + 2);
                }
                s.push('\n');
                add_spaces(s, indent);
                s.push('}');
            }
            Value::Array(a) if !a.is_empty() => {
                s.push_str("[\n");
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        s.push_str(",\n");
                    }
                    v.write_pretty(s, true, indent + 2);
                }
                s.push('\n');
                add_spaces(s, indent);
                s.push(']');
            }
            _ => {
                write!(s, "{self}").unwrap();
            }
        }
    }
}

fn add_spaces(s: &mut String, n: usize) {
    s.extend(std::iter::repeat_n(' ', n));
}

/// Writes compact JSON, without any whitespace.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Value::Null => f.write_str("null"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Float(x) => f.write_str(&format_float(*x)),
            Value::RawNumber(s) => f.write_str(s),
            Value::String(s) => f.write_str(&escape(s)),
            Value::Array(a) => {
                f.write_char('[')?;
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_char(']')
            }
            Value::Object(o) => {
                f.write_char('{')?;
                for (i, (k, v)) in o.0.iter().enumerate() {
                    if i > 0 {
                        f.write_char(',')?;
                    }
                    write!(f, "{}:{v}", escape(k))?;
                }
                f.write_char('}')
            }
        }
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

/// Returns `s` as a JSON string, with quotes.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    escape_into(&mut out, s);
    out
}

pub fn escape_into(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            '\t' => out.push_str("\\t"),
            '\x0b' => out.push_str("\\u000b"),
            '\r' => out.push_str("\\r"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\0'..='\x07' => write!(out, "\\u000{}", c as u8).unwrap(),
            '\x0e'..='\x1f' => write!(out, "\\u00{:02X}", c as u8).unwrap(),
            _ => out.push(c),
        }
    }
    out.push('"');
}

#[derive(Clone, Copy, PartialEq)]
enum Tok {
    Error,
    Eof,
    String,
    Int,
    Float,
    True,
    False,
    Null,
    CurlyLe,
    CurlyRi,
    BracketLe,
    BracketRi,
    Colon,
    Comma,
}

impl Tok {
    fn describe(self) -> &'static str {
        match self {
            Tok::Error => "invalid token",
            Tok::Eof => "EOF",
            Tok::String => "string literal",
            Tok::Int => "int literal",
            Tok::Float => "float literal",
            Tok::True => "true",
            Tok::False => "false",
            Tok::Null => "null",
            Tok::CurlyLe => "{",
            Tok::CurlyRi => "}",
            Tok::BracketLe => "[",
            Tok::BracketRi => "]",
            Tok::Colon => ":",
            Tok::Comma => ",",
        }
    }
}

const DEPTH_LIMIT: usize = 1000;

struct Parser<'a> {
    buf: &'a [u8],
    pos: usize,
    line: usize,
    line_start: usize,
    tok: Tok,
    /// The bytes of the current string or number token.
    a: Vec<u8>,
    filename: &'a str,
}

/// Parses `s` as a single JSON value. On failure, returns an error message
/// that begins with `filename`, and the line and column of the problem.
pub fn parse(s: &str, filename: &str) -> Result<Value, String> {
    let mut p = Parser {
        buf: s.as_bytes(),
        pos: 0,
        line: 1,
        line_start: 0,
        tok: Tok::Eof,
        a: Vec::new(),
        filename,
    };
    p.next_tok();
    let value = p.parse_value(0)?;
    p.eat(Tok::Eof)?;
    Ok(value)
}

impl Parser<'_> {
    /// Returns the byte at `pos`, or 0 at the end of the input.
    fn at(&self, pos: usize) -> u8 {
        self.buf.get(pos).copied().unwrap_or(0)
    }

    fn error(&self, expected: &str) -> String {
        format!(
            "{}({}, {}) Error: {expected} expected",
            self.filename,
            self.line,
            self.pos - self.line_start
        )
    }

    fn eat(&mut self, tok: Tok) -> Result<(), String> {
        if self.tok == tok {
            self.next_tok();
            Ok(())
        } else {
            Err(self.error(tok.describe()))
        }
    }

    fn handle_newline(&mut self, pos: usize) -> usize {
        self.line += 1;
        let mut pos = pos + 1;
        if self.at(pos - 1) == b'\r' && self.at(pos) == b'\n' {
            pos += 1;
        }
        self.line_start = pos;
        pos
    }

    fn next_tok(&mut self) {
        self.a.clear();
        while matches!(self.at(self.pos), b' ' | b'\t' | b'\r' | b'\n') {
            if matches!(self.at(self.pos), b' ' | b'\t') {
                self.pos += 1;
            } else {
                self.pos = self.handle_newline(self.pos);
            }
        }
        self.tok = match self.at(self.pos) {
            b'-' | b'.' | b'0'..=b'9' => {
                self.parse_number();
                if self.a.iter().any(|c| matches!(c, b'.' | b'e' | b'E')) {
                    Tok::Float
                } else {
                    Tok::Int
                }
            }
            b'"' => self.parse_string(),
            0 => Tok::Eof,
            c @ (b'a'..=b'z' | b'A'..=b'Z' | b'_') => {
                let _ = c;
                while self.at(self.pos).is_ascii_alphanumeric() || self.at(self.pos) == b'_' {
                    self.a.push(self.at(self.pos));
                    self.pos += 1;
                }
                match self.a.as_slice() {
                    b"null" => Tok::Null,
                    b"true" => Tok::True,
                    b"false" => Tok::False,
                    _ => Tok::Error,
                }
            }
            c => {
                self.pos += 1;
                match c {
                    b'[' => Tok::BracketLe,
                    b'{' => Tok::CurlyLe,
                    b']' => Tok::BracketRi,
                    b'}' => Tok::CurlyRi,
                    b',' => Tok::Comma,
                    b':' => Tok::Colon,
                    _ => Tok::Error,
                }
            }
        };
    }

    fn take_digits(&mut self) {
        while self.at(self.pos).is_ascii_digit() {
            self.a.push(self.at(self.pos));
            self.pos += 1;
        }
    }

    fn parse_number(&mut self) {
        if self.at(self.pos) == b'-' {
            self.a.push(b'-');
            self.pos += 1;
        }
        if self.at(self.pos) == b'.' {
            self.a.extend_from_slice(b"0.");
            self.pos += 1;
        } else {
            self.take_digits();
            if self.at(self.pos) == b'.' {
                self.a.push(b'.');
                self.pos += 1;
            }
        }
        self.take_digits();
        if matches!(self.at(self.pos), b'e' | b'E') {
            self.a.push(self.at(self.pos));
            self.pos += 1;
            if matches!(self.at(self.pos), b'+' | b'-') {
                self.a.push(self.at(self.pos));
                self.pos += 1;
            }
            self.take_digits();
        }
    }

    /// Parses 4 hex digits. Returns `None` at the first non-hex character,
    /// leaving `pos` there.
    fn parse_utf16_escape(&mut self) -> Option<u32> {
        let mut r = 0;
        for _ in 0..4 {
            let d = (self.at(self.pos) as char).to_digit(16)?;
            r = r * 16 + d;
            self.pos += 1;
        }
        Some(r)
    }

    fn parse_string(&mut self) -> Tok {
        self.pos += 1;
        loop {
            match self.at(self.pos) {
                0 => {
                    return Tok::Error;
                }
                b'"' => {
                    self.pos += 1;
                    break;
                }
                b'\\' => {
                    let c = self.at(self.pos + 1);
                    let unescaped = match c {
                        b'\\' | b'"' | b'\'' | b'/' => Some(c),
                        b'b' => Some(b'\x08'),
                        b'f' => Some(b'\x0c'),
                        b'n' => Some(b'\n'),
                        b'r' => Some(b'\r'),
                        b't' => Some(b'\t'),
                        b'v' => Some(b'\x0b'),
                        _ => None,
                    };
                    if let Some(u) = unescaped {
                        self.a.push(u);
                        self.pos += 2;
                    } else if c == b'u' {
                        self.pos += 2;
                        let Some(mut r) = self.parse_utf16_escape() else {
                            break;
                        };
                        if r & 0xfc00 == 0xd800 {
                            if self.at(self.pos) != b'\\' || self.at(self.pos + 1) != b'u' {
                                break;
                            }
                            self.pos += 2;
                            match self.parse_utf16_escape() {
                                Some(s) if s & 0xfc00 == 0xdc00 && s > 0 => {
                                    r = 0x10000 + (((r - 0xd800) << 10) | (s - 0xdc00));
                                }
                                _ => break,
                            }
                        }
                        let c = char::from_u32(r).unwrap_or(char::REPLACEMENT_CHARACTER);
                        self.a
                            .extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    } else {
                        // Keep the backslash of an unknown escape sequence.
                        self.a.push(b'\\');
                        self.pos += 1;
                    }
                }
                c @ (b'\r' | b'\n') => {
                    self.pos = self.handle_newline(self.pos);
                    self.a.push(c);
                }
                c => {
                    self.a.push(c);
                    self.pos += 1;
                }
            }
        }
        Tok::String
    }

    fn take_a(&mut self) -> String {
        String::from_utf8_lossy(&std::mem::take(&mut self.a)).into_owned()
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, String> {
        let value = match self.tok {
            Tok::String => Value::String(self.take_a()),
            Tok::Int => {
                let s = self.take_a();
                s.parse().map_or(Value::RawNumber(s), Value::Int)
            }
            Tok::Float => {
                let s = self.take_a();
                s.parse().map_or(Value::RawNumber(s), Value::Float)
            }
            Tok::True => Value::Bool(true),
            Tok::False => Value::Bool(false),
            Tok::Null => Value::Null,
            Tok::CurlyLe => {
                if depth > DEPTH_LIMIT {
                    return Err(self.error("}"));
                }
                let mut o = Object::default();
                self.next_tok();
                while self.tok != Tok::CurlyRi {
                    if self.tok != Tok::String {
                        return Err(self.error("string literal as key"));
                    }
                    let key = self.take_a();
                    self.next_tok();
                    self.eat(Tok::Colon)?;
                    let v = self.parse_value(depth + 1)?;
                    o.insert(key, v);
                    if self.tok != Tok::Comma {
                        break;
                    }
                    self.next_tok();
                    if self.tok == Tok::CurlyRi {
                        return Err(self.error("found trailing comma. } or key/value pair"));
                    }
                }
                self.eat(Tok::CurlyRi)?;
                return Ok(Value::Object(o));
            }
            Tok::BracketLe => {
                if depth > DEPTH_LIMIT {
                    return Err(self.error("]"));
                }
                let mut a = Vec::new();
                self.next_tok();
                while self.tok != Tok::BracketRi {
                    a.push(self.parse_value(depth + 1)?);
                    if self.tok != Tok::Comma {
                        break;
                    }
                    self.next_tok();
                    if self.tok == Tok::BracketRi {
                        return Err(self.error("found trailing comma. ] or array item"));
                    }
                }
                self.eat(Tok::BracketRi)?;
                return Ok(Value::Array(a));
            }
            _ => return Err(self.error("{")),
        };
        self.next_tok();
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_each_line_is_invalid(s: &str) {
        for line in s.lines() {
            assert!(
                parse(line.trim(), "").is_err(),
                "{line:?} should be invalid"
            );
        }
    }

    #[test]
    fn valid_empty_array_and_object() {
        assert_eq!(parse("[]", ""), Ok(Value::Array(vec![])));
        assert_eq!(parse("{}", ""), Ok(Value::Object(Object::default())));
        assert_eq!(
            parse("\n\n     {}\n\n", ""),
            Ok(Value::Object(Object::default()))
        );
    }

    #[test]
    fn invalid_empty_string() {
        assert!(parse("", "").is_err());
    }

    #[test]
    fn invalid_fragments_of_valid_json() {
        assert_each_line_is_invalid("[][]\n{}{}\n{}[]\n[]{}\n[] []\n{} {}");
        assert!(parse("[]\n{}", "").is_err());
    }

    #[test]
    fn invalid_commas() {
        assert_each_line_is_invalid(",");
        assert_each_line_is_invalid(
            "[,\n[ ,\n{,\n{ ,\n{\",}\n{\"a,}\n{\"a\",}\n{\"a\":,}\n{\"a\": ,}\n{ , ",
        );
        assert_each_line_is_invalid("[,]\n[, ]\n{,}\n{, }");
    }

    #[test]
    fn invalid_trailing_commas() {
        assert_each_line_is_invalid("[1,]\n[1, ]\n[1, 2,]\n[1, 2, ]");
        assert_each_line_is_invalid("{\"a\": 1,}\n{\"a\": 1, \"b\": 2,}");
        assert_each_line_is_invalid(
            "{\"a\": [1,],}\n{\"a\": [1, 2,], \"b\": 3}\n{\"a\": [1, 2,], \"b\": 3,}",
        );
    }

    #[test]
    fn invalid_comments() {
        assert!(
            parse(
                "{\n  \"a\": 1,\n  \"b\": 2, // here is a line comment\n  \"c\": 3\n}",
                ""
            )
            .is_err()
        );
        assert!(
            parse(
                "{\n  \"a\": 1,\n  /* here is\n a multi-line\n comment */\n  \"b\": 2\n}",
                ""
            )
            .is_err()
        );
    }

    #[test]
    fn error_messages() {
        assert_eq!(
            parse("{\n  \"a\": 1,\n}", "f.json"),
            Err("f.json(3, 1) Error: found trailing comma. } or key/value pair expected".into())
        );
        assert_eq!(parse("[1 2]", "f"), Err("f(1, 4) Error: ] expected".into()));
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

    #[test]
    fn pretty() {
        let v = parse(r#"{"a": [1, {"b": []}, {}], "c": {"d": null}}"#, "").unwrap();
        let expected = "{\n  \"a\": [\n    1,\n    {\n      \"b\": []\n    },\n    {}\n  ],\n  \"c\": {\n    \"d\": null\n  }\n}";
        assert_eq!(v.pretty(), expected);
        assert_eq!(v.to_string(), r#"{"a":[1,{"b":[]},{}],"c":{"d":null}}"#);
    }
}
