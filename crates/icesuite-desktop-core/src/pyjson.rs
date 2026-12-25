// SPDX-License-Identifier: LGPL-2.1-or-later
//! JSON text exactly as Python's `json.dumps` writes it (`ensure_ascii`, default separators, optional
//! `indent`), so the `steam` command's output matches the Python helper's byte for byte.

use serde_json::Value;
use std::fmt::Write;

/// `json.dumps(value)` (`indent=None`) or `json.dumps(value, indent=n)`.
pub fn dumps(value: &Value, indent: Option<usize>) -> String {
    let mut out = String::new();
    write_value(&mut out, value, indent, 0);
    out
}

fn newline(out: &mut String, indent: Option<usize>, level: usize) {
    if let Some(n) = indent {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', n * level));
    }
}

fn write_value(out: &mut String, v: &Value, indent: Option<usize>, level: usize) {
    // With an indent, Python's item separator is "," (the newline follows); without, ", ".
    let item_sep = if indent.is_some() { "," } else { ", " };
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            let _ = write!(out, "{n}");
        }
        Value::String(s) => write_str(out, s),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(item_sep);
                }
                newline(out, indent, level + 1);
                write_value(out, x, indent, level + 1);
            }
            newline(out, indent, level);
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push_str(item_sep);
                }
                newline(out, indent, level + 1);
                write_str(out, k);
                out.push_str(": ");
                write_value(out, x, indent, level + 1);
            }
            newline(out, indent, level);
            out.push('}');
        }
    }
}

fn write_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn matches_python_indent_1() {
        // python3 -c 'import json; print(json.dumps({"a": [1, {"b": None}], "c": [], "d": {}, "e": True}, indent=1))'
        let v = json!({"a": [1, {"b": null}], "c": [], "d": {}, "e": true});
        assert_eq!(
            dumps(&v, Some(1)),
            "{\n \"a\": [\n  1,\n  {\n   \"b\": null\n  }\n ],\n \"c\": [],\n \"d\": {},\n \"e\": true\n}"
        );
    }

    #[test]
    fn matches_python_compact() {
        assert_eq!(dumps(&json!({"steam": false}), None), "{\"steam\": false}");
        assert_eq!(dumps(&json!([1, 2]), None), "[1, 2]");
    }

    #[test]
    fn escapes_as_python() {
        // json.dumps("é\x7f\x01\"\\ 😀")
        assert_eq!(
            dumps(&json!("é\u{7f}\u{1}\"\\ 😀"), None),
            "\"\\u00e9\\u007f\\u0001\\\"\\\\ \\ud83d\\ude00\""
        );
    }
}
