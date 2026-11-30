//! Helpers to write pretty-printed JSON, with keys in a chosen order.
//!
//! Each `add_*` function appends a newline, indentation, a key, its value and
//! a comma. After adding the last key/value pair of an object, call
//! `remove_comma`.

use crate::json::escape_into;

pub fn add_newline_and_indent(s: &mut String, indent_level: usize) {
    s.push('\n');
    s.extend(std::iter::repeat_n(' ', 2 * indent_level));
}

fn add_key(s: &mut String, key: &str, indent_level: usize) {
    add_newline_and_indent(s, indent_level);
    escape_into(s, key);
    s.push_str(": ");
}

pub fn add_array(s: &mut String, key: &str, val: &[String], indent_level: usize) {
    add_key(s, key, indent_level);
    if val.is_empty() {
        s.push_str("[],");
        return;
    }
    s.push('[');
    for (i, item) in val.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        add_newline_and_indent(s, indent_level + 1);
        escape_into(s, item);
    }
    add_newline_and_indent(s, indent_level);
    s.push_str("],");
}

pub fn add_null(s: &mut String, key: &str, indent_level: usize) {
    add_key(s, key, indent_level);
    s.push_str("null,");
}

pub fn add_string(s: &mut String, key: &str, val: &str, indent_level: usize) {
    add_key(s, key, indent_level);
    escape_into(s, val);
    s.push(',');
}

pub fn add_bool(s: &mut String, key: &str, val: bool, indent_level: usize) {
    add_key(s, key, indent_level);
    s.push_str(if val { "true," } else { "false," });
}

pub fn add_int(s: &mut String, key: &str, val: i64, indent_level: usize) {
    add_key(s, key, indent_level);
    s.push_str(&val.to_string());
    s.push(',');
}

/// Appends `key` and the opening `open` character of an object or array.
pub fn open(s: &mut String, key: &str, open: char, indent_level: usize) {
    add_key(s, key, indent_level);
    s.push(open);
}

/// Removes a final comma, and appends the closing character `close`.
pub fn close(s: &mut String, close: &str, indent_level: usize) {
    remove_comma(s);
    add_newline_and_indent(s, indent_level);
    s.push_str(close);
}

/// Removes the final character from `s`, if that character is a comma.
pub fn remove_comma(s: &mut String) {
    if s.ends_with(',') {
        s.pop();
    }
}

/// Appends a `{` to start an object inside an array.
pub fn open_item(s: &mut String, indent_level: usize) {
    add_newline_and_indent(s, indent_level);
    s.push('{');
}
