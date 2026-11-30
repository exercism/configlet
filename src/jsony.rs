//! A lenient JSON decoder for configlet's strongly typed config files.
//!
//! The decoder ignores unknown keys, keeps default values for missing keys,
//! and treats `null` as the default value. On failure it gives the same error
//! messages as `jsony`, the Nim library used by the Nim implementation of
//! configlet, because configlet prints those messages to the user.

use crate::json::{Object, Value};

pub struct Error {
    pub msg: String,
    pub offset: usize,
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait Decode: Sized {
    fn decode(d: &mut Decoder) -> Result<Self>;
}

pub struct Decoder<'a> {
    s: &'a [u8],
    i: usize,
}

/// Decodes `s` as a `T`. Trailing data after the value is ignored.
pub fn from_str<T: Decode>(s: &str) -> Result<T> {
    T::decode(&mut Decoder::new(s))
}

/// Returns `msg` and `contents` as `(line, col): msg`, where the error is at
/// `offset` in `contents`.
pub fn located_message(e: &Error, contents: &str) -> String {
    let (mut line, mut col) = (1, 1);
    for (i, c) in contents.bytes().enumerate() {
        if i == e.offset {
            break;
        } else if c == b'\n' {
            line += 1;
            col = 0;
        }
        col += 1;
    }
    format!("({line}, {col}): {}", e.msg)
}

impl<'a> Decoder<'a> {
    pub fn new(s: &'a str) -> Self {
        Decoder {
            s: s.as_bytes(),
            i: 0,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn error<T>(&self, msg: impl Into<String>) -> Result<T> {
        Err(Error {
            msg: msg.into(),
            offset: self.i,
        })
    }

    fn eat_space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\t' | b'\r')) {
            self.i += 1;
        }
    }

    fn eat_char(&mut self, c: u8) -> Result<()> {
        self.eat_space();
        match self.peek() {
            None => self.error(format!("Expected {} but end reached.", c as char)),
            Some(x) if x == c => {
                self.i += 1;
                Ok(())
            }
            Some(x) => {
                let got = String::from_utf8_lossy(&[x]).into_owned();
                self.error(format!("Expected {} but got {got} instead.", c as char))
            }
        }
    }

    /// Returns true if the next 4 bytes are `null` (and the input continues
    /// after them), consuming them.
    pub fn eat_null(&mut self) -> bool {
        self.eat_space();
        if self.i + 3 < self.s.len() && &self.s[self.i..self.i + 4] == b"null" {
            self.i += 4;
            true
        } else {
            false
        }
    }

    fn at(&self, i: usize) -> u8 {
        self.s.get(i).copied().unwrap_or(0)
    }

    fn peek_is(&self, c: u8) -> bool {
        self.peek() == Some(c)
    }

    /// Reads a number, boolean or other bare word.
    fn parse_symbol(&mut self) -> &str {
        self.eat_space();
        let start = self.i;
        while let Some(c) = self.peek() {
            if matches!(c, b',' | b'}' | b']' | b' ' | b'\n' | b'\t' | b'\r') {
                break;
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.s[start..self.i]).unwrap_or("")
    }

    fn parse_unicode_escape(&mut self) -> Result<u32> {
        self.i += 1;
        let hex = |d: &Self, i: usize| -> Result<u32> {
            let digits = d.s.get(i..i + 4).unwrap_or(b"");
            std::str::from_utf8(digits)
                .ok()
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .map_or_else(|| d.error("invalid hex"), Ok)
        };
        let mut r = hex(self, self.i)?;
        self.i += 3;
        if r & 0xfc00 == 0xd800 {
            self.i += 1;
            if self.at(self.i) != b'\\' {
                return self.error("Found an Orphan Surrogate.");
            }
            self.i += 1;
            if self.at(self.i) != b'u' {
                return self.error("Found an Orphan Surrogate.");
            }
            self.i += 1;
            let next = hex(self, self.i)?;
            self.i += 3;
            if next & 0xfc00 == 0xdc00 {
                r = 0x10000 + (((r - 0xd800) << 10) | (next - 0xdc00));
            }
        }
        Ok(r)
    }

    fn parse_string(&mut self) -> Result<String> {
        let mut v = Vec::new();
        while let Some(c) = self.peek() {
            match c {
                b'"' => break,
                b'\\' => {
                    self.i += 1;
                    let c = self.at(self.i);
                    match c {
                        b'b' => v.push(b'\x08'),
                        b'f' => v.push(b'\x0c'),
                        b'n' => v.push(b'\n'),
                        b'r' => v.push(b'\r'),
                        b't' => v.push(b'\t'),
                        b'u' => {
                            let r = self.parse_unicode_escape()?;
                            let c = char::from_u32(r).unwrap_or(char::REPLACEMENT_CHARACTER);
                            v.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        _ => v.push(c),
                    }
                }
                _ => v.push(c),
            }
            self.i += 1;
        }
        self.eat_char(b'"')?;
        Ok(String::from_utf8_lossy(&v).into_owned())
    }

    fn skip_value(&mut self) -> Result<()> {
        self.eat_space();
        match self.peek() {
            Some(b'{') => {
                self.i += 1;
                while self.peek().is_some() {
                    self.eat_space();
                    if self.peek_is(b'}') {
                        break;
                    }
                    self.skip_value()?;
                    self.eat_char(b':')?;
                    self.skip_value()?;
                    self.eat_space();
                    if self.peek_is(b',') {
                        self.i += 1;
                    }
                }
                self.eat_char(b'}')
            }
            Some(b'[') => {
                self.i += 1;
                while self.peek().is_some() {
                    self.eat_space();
                    if self.peek_is(b']') {
                        break;
                    }
                    self.skip_value()?;
                    self.eat_space();
                    if self.peek_is(b',') {
                        self.i += 1;
                    }
                }
                self.eat_char(b']')
            }
            Some(b'"') => String::decode(self).map(|_| ()),
            _ => {
                self.parse_symbol();
                Ok(())
            }
        }
    }

    /// Decodes a JSON object, calling `on_key` for each key. `on_key` decodes
    /// the value and returns `true` if it knows the key; otherwise the value
    /// is skipped. Returns `None` for `null`.
    pub fn object<T: Default>(
        &mut self,
        mut on_key: impl FnMut(&mut T, &str, &mut Self) -> Result<bool>,
    ) -> Result<Option<T>> {
        if self.eat_null() {
            return Ok(None);
        }
        self.eat_char(b'{')?;
        let mut v = T::default();
        while self.peek().is_some() {
            self.eat_space();
            if self.peek_is(b'}') {
                break;
            }
            let key = String::decode(self)?;
            self.eat_char(b':')?;
            if !on_key(&mut v, &key, self)? {
                self.skip_value()?;
            }
            self.eat_space();
            if self.peek_is(b',') {
                self.i += 1;
            } else {
                break;
            }
        }
        self.eat_char(b'}')?;
        Ok(Some(v))
    }

    /// Decodes an array of unique values, keeping the first occurrence of each.
    pub fn set<T: Decode + PartialEq>(&mut self) -> Result<Vec<T>> {
        self.eat_char(b'[')?;
        let mut v = Vec::new();
        loop {
            self.eat_space();
            if self.peek_is(b']') {
                break;
            }
            let e = T::decode(self)?;
            if !v.contains(&e) {
                v.push(e);
            }
            self.eat_space();
            if self.peek_is(b',') {
                self.i += 1;
            }
        }
        self.eat_char(b']')?;
        Ok(v)
    }

    /// Decodes a string that must be one of `values`, comparing like Nim's
    /// `parseEnum` (the first character exactly, and then ignoring case and
    /// underscores).
    pub fn enumeration<T: Copy>(&mut self, values: &[(&str, T)]) -> Result<T> {
        self.eat_space();
        if self.peek_is(b'"') {
            let s = String::decode(self)?;
            values
                .iter()
                .find(|(name, _)| nim_ident_eq(name, &s))
                .map_or_else(|| self.error("Can't parse enum."), |(_, v)| Ok(*v))
        } else {
            let sym = self.parse_symbol().to_owned();
            match sym.parse::<usize>().ok().and_then(|n| values.get(n)) {
                Some((_, v)) => Ok(*v),
                None => self.error("Can't parse enum."),
            }
        }
    }
}

fn nim_ident_eq(a: &str, b: &str) -> bool {
    let norm = |s: &str| -> String {
        s.chars()
            .enumerate()
            .filter(|&(i, c)| i == 0 || c != '_')
            .map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() })
            .collect()
    };
    norm(a) == norm(b)
}

impl Decode for String {
    fn decode(d: &mut Decoder) -> Result<Self> {
        if d.eat_null() {
            return Ok(String::new());
        }
        d.eat_char(b'"')?;
        d.parse_string()
    }
}

impl Decode for bool {
    fn decode(d: &mut Decoder) -> Result<Self> {
        d.eat_space();
        let rest = &d.s[d.i..];
        if rest.len() > 3 && rest.starts_with(b"true") {
            d.i += 4;
            Ok(true)
        } else if rest.len() > 5 && rest.starts_with(b"false") {
            d.i += 5;
            Ok(false)
        } else {
            d.error("Boolean true or false expected.")
        }
    }
}

impl Decode for i64 {
    fn decode(d: &mut Decoder) -> Result<Self> {
        d.eat_space();
        if d.peek_is(b'+') {
            d.i += 1;
        }
        let negative = d.peek_is(b'-');
        if negative {
            d.i += 1;
        }
        d.eat_space();
        let start = d.i;
        let mut n: u64 = 0;
        while let Some(c @ b'0'..=b'9') = d.peek() {
            n = n.wrapping_mul(10).wrapping_add((c - b'0') as u64);
            d.i += 1;
        }
        if start == d.i {
            return d.error("Number expected.");
        }
        let n = n as i64;
        Ok(if negative { n.wrapping_neg() } else { n })
    }
}

impl<T: Decode> Decode for Vec<T> {
    fn decode(d: &mut Decoder) -> Result<Self> {
        d.eat_char(b'[')?;
        let mut v = Vec::new();
        while d.peek().is_some() {
            d.eat_space();
            if d.peek_is(b']') {
                break;
            }
            v.push(T::decode(d)?);
            d.eat_space();
            if d.peek_is(b',') {
                d.i += 1;
            } else {
                break;
            }
        }
        d.eat_char(b']')?;
        Ok(v)
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(d: &mut Decoder) -> Result<Self> {
        if d.eat_null() {
            Ok(None)
        } else {
            T::decode(d).map(Some)
        }
    }
}

impl Decode for Value {
    fn decode(d: &mut Decoder) -> Result<Self> {
        d.eat_space();
        match d.peek() {
            Some(b'{') => {
                d.i += 1;
                let mut o = Object::default();
                while d.peek().is_some() {
                    d.eat_space();
                    if d.peek_is(b'}') {
                        break;
                    }
                    let k = String::decode(d)?;
                    d.eat_char(b':')?;
                    let v = Value::decode(d)?;
                    o.insert(k, v);
                    d.eat_space();
                    if d.peek_is(b',') {
                        d.i += 1;
                    }
                }
                d.eat_char(b'}')?;
                Ok(Value::Object(o))
            }
            Some(b'[') => {
                d.i += 1;
                let mut a = Vec::new();
                while d.peek().is_some() {
                    d.eat_space();
                    if d.peek_is(b']') {
                        break;
                    }
                    a.push(Value::decode(d)?);
                    d.eat_space();
                    if d.peek_is(b',') {
                        d.i += 1;
                    }
                }
                d.eat_char(b']')?;
                Ok(Value::Array(a))
            }
            Some(b'"') => String::decode(d).map(Value::String),
            _ => {
                let sym = d.parse_symbol().to_owned();
                match sym.as_str() {
                    "null" => Ok(Value::Null),
                    "true" => Ok(Value::Bool(true)),
                    "false" => Ok(Value::Bool(false)),
                    s if s.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+') => {
                        if let Ok(n) = s.parse() {
                            Ok(Value::Int(n))
                        } else if let Ok(x) = s.parse() {
                            Ok(Value::Float(x))
                        } else {
                            d.error("Invalid number.")
                        }
                    }
                    _ => d.error("Unexpected."),
                }
            }
        }
    }
}

/// Implements `Decode` for a struct, mapping each JSON key to a field.
/// A key in snake_case may also be given in camelCase, as jsony allows.
#[macro_export]
macro_rules! decode_struct {
    ($ty:ty { $($key:literal $(| $alt:literal)? => $field:ident),* $(,)? }) => {
        impl $crate::jsony::Decode for $ty {
            fn decode(d: &mut $crate::jsony::Decoder) -> $crate::jsony::Result<Self> {
                d.object(|v: &mut Self, key, d| {
                    match key {
                        $($key $(| $alt)? => v.$field = $crate::jsony::Decode::decode(d)?,)*
                        _ => return Ok(false),
                    }
                    Ok(true)
                })
                .map(Option::unwrap_or_default)
            }
        }
    };
}
