//! Minimal JSON value, parser, and serializer.
//!
//! Ingot does not use a JSON crate. The parser is bounded by input size,
//! nesting depth, node count, and string length, and it rejects non-finite
//! numbers. Object key order is preserved for deterministic reports.

use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(Vec<(String, Value)>),
}

impl Value {
    pub fn object() -> Self {
        Value::Object(Vec::new())
    }

    pub fn array() -> Self {
        Value::Array(Vec::new())
    }

    pub fn str(s: impl Into<String>) -> Self {
        Value::String(s.into())
    }

    pub fn num(n: impl Into<f64>) -> Self {
        Value::Number(n.into())
    }

    pub fn set(&mut self, key: &str, value: Value) {
        if let Value::Object(entries) = self {
            if let Some(slot) = entries.iter_mut().find(|(k, _)| k == key) {
                slot.1 = value;
            } else {
                entries.push((key.to_string(), value));
            }
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(entries) => entries
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn index(&self, i: usize) -> Option<&Value> {
        match self {
            Value::Array(items) => items.get(i),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&[(String, Value)]> {
        match self {
            Value::Object(entries) => Some(entries),
            _ => None,
        }
    }

    pub fn to_string(&self) -> String {
        let mut out = String::new();
        write_value(self, &mut out, None, 0);
        out
    }

    pub fn to_string_pretty(&self) -> String {
        let mut out = String::new();
        write_value(self, &mut out, Some(2), 0);
        out
    }
}

/// Parser limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JsonLimits {
    pub max_bytes: usize,
    pub max_depth: usize,
    pub max_nodes: usize,
    pub max_string: usize,
}

impl Default for JsonLimits {
    fn default() -> Self {
        Self {
            max_bytes: 32 * 1024 * 1024,
            max_depth: 128,
            max_nodes: 2_000_000,
            max_string: 4 * 1024 * 1024,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct JsonError {
    pub offset: usize,
    pub message: &'static str,
}

impl std::fmt::Display for JsonError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "JSON error at byte {}: {}", self.offset, self.message)
    }
}

impl std::error::Error for JsonError {}

/// Parse a JSON document.
pub fn parse(text: &str) -> Result<Value, JsonError> {
    parse_with_limits(text, JsonLimits::default())
}

pub fn parse_with_limits(text: &str, limits: JsonLimits) -> Result<Value, JsonError> {
    if text.len() > limits.max_bytes {
        return Err(JsonError {
            offset: 0,
            message: "input exceeds byte limit",
        });
    }
    let mut p = Parser {
        bytes: text.as_bytes(),
        pos: 0,
        limits,
        nodes: 0,
    };
    p.skip_ws();
    let value = p.parse_value(0)?;
    p.skip_ws();
    if p.pos != p.bytes.len() {
        return Err(p.err("trailing characters"));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    limits: JsonLimits,
    nodes: usize,
}

impl<'a> Parser<'a> {
    fn err(&self, message: &'static str) -> JsonError {
        JsonError {
            offset: self.pos,
            message,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b == b' ' || b == b'\n' || b == b'\r' || b == b'\t' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn count_node(&mut self) -> Result<(), JsonError> {
        self.nodes += 1;
        if self.nodes > self.limits.max_nodes {
            return Err(self.err("node limit exceeded"));
        }
        Ok(())
    }

    fn parse_value(&mut self, depth: usize) -> Result<Value, JsonError> {
        if depth > self.limits.max_depth {
            return Err(self.err("depth limit exceeded"));
        }
        self.count_node()?;
        match self.peek() {
            Some(b'n') => {
                self.expect_literal(b"null")?;
                Ok(Value::Null)
            }
            Some(b't') => {
                self.expect_literal(b"true")?;
                Ok(Value::Bool(true))
            }
            Some(b'f') => {
                self.expect_literal(b"false")?;
                Ok(Value::Bool(false))
            }
            Some(b'"') => Ok(Value::String(self.parse_string()?)),
            Some(b'[') => {
                self.pos += 1;
                self.skip_ws();
                let mut items = Vec::new();
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value(depth + 1)?);
                    self.skip_ws();
                    match self.bump() {
                        Some(b',') => continue,
                        Some(b']') => break,
                        _ => return Err(self.err("expected ',' or ']'")),
                    }
                }
                Ok(Value::Array(items))
            }
            Some(b'{') => {
                self.pos += 1;
                self.skip_ws();
                let mut entries = Vec::new();
                if self.peek() == Some(b'}') {
                    self.pos += 1;
                    return Ok(Value::Object(entries));
                }
                loop {
                    self.skip_ws();
                    if self.peek() != Some(b'"') {
                        return Err(self.err("expected object key"));
                    }
                    let key = self.parse_string()?;
                    self.skip_ws();
                    if self.bump() != Some(b':') {
                        return Err(self.err("expected ':'"));
                    }
                    self.skip_ws();
                    let value = self.parse_value(depth + 1)?;
                    entries.push((key, value));
                    self.skip_ws();
                    match self.bump() {
                        Some(b',') => continue,
                        Some(b'}') => break,
                        _ => return Err(self.err("expected ',' or '}'")),
                    }
                }
                Ok(Value::Object(entries))
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            _ => Err(self.err("expected value")),
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), JsonError> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(self.err("invalid literal"))
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        if self.bump() != Some(b'"') {
            return Err(self.err("expected string"));
        }
        let mut out = String::new();
        loop {
            let b = self.bump().ok_or_else(|| self.err("unterminated string"))?;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.bump().ok_or_else(|| self.err("unterminated escape"))?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let c = self.bump().ok_or_else(|| self.err("short unicode escape"))?;
                                code = (code << 4)
                                    | match c {
                                        b'0'..=b'9' => (c - b'0') as u32,
                                        b'a'..=b'f' => (c - b'a' + 10) as u32,
                                        b'A'..=b'F' => (c - b'A' + 10) as u32,
                                        _ => return Err(self.err("invalid unicode escape")),
                                    };
                            }
                            // Handle a UTF-16 surrogate pair.
                            if (0xD800..=0xDBFF).contains(&code)
                                && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                            {
                                self.pos += 2;
                                let mut low = 0u32;
                                for _ in 0..4 {
                                    let c = self
                                        .bump()
                                        .ok_or_else(|| self.err("short surrogate"))?;
                                    low = (low << 4)
                                        | match c {
                                            b'0'..=b'9' => (c - b'0') as u32,
                                            b'a'..=b'f' => (c - b'a' + 10) as u32,
                                            b'A'..=b'F' => (c - b'A' + 10) as u32,
                                            _ => return Err(self.err("invalid surrogate")),
                                        };
                                }
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                } else {
                                    return Err(self.err("invalid low surrogate"));
                                }
                            }
                            out.push(char::from_u32(code).ok_or_else(|| self.err("invalid code point"))?);
                        }
                        _ => return Err(self.err("invalid escape")),
                    }
                }
                0x00..=0x1f => return Err(self.err("control character in string")),
                _ => {
                    // Decode the UTF-8 sequence. The input is a &str, so the
                    // byte sequence is already valid UTF-8; walk one char.
                    let start = self.pos - 1;
                    let extra = if b < 0x80 {
                        0
                    } else if b >> 5 == 0b110 {
                        1
                    } else if b >> 4 == 0b1110 {
                        2
                    } else if b >> 3 == 0b11110 {
                        3
                    } else {
                        return Err(self.err("invalid UTF-8 lead byte"));
                    };
                    let end = start + 1 + extra;
                    if end > self.bytes.len() {
                        return Err(self.err("truncated UTF-8 sequence"));
                    }
                    let text = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| self.err("invalid UTF-8"))?;
                    let ch = text.chars().next().ok_or_else(|| self.err("invalid UTF-8"))?;
                    out.push(ch);
                    self.pos = end;
                }
            }
            if out.len() > self.limits.max_string {
                return Err(self.err("string limit exceeded"));
            }
        }
    }

    fn parse_number(&mut self) -> Result<Value, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.bump() {
            Some(b'0') => {}
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("invalid number")),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("invalid fraction"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("invalid exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| self.err("invalid number encoding"))?;
        let n: f64 = text.parse().map_err(|_| self.err("number parse failure"))?;
        if !n.is_finite() {
            return Err(self.err("non-finite number"));
        }
        Ok(Value::Number(n))
    }
}

fn write_value(value: &Value, out: &mut String, indent: Option<usize>, depth: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => {
            if n.is_finite() {
                let _ = write!(out, "{}", format_number(*n));
            } else {
                out.push_str("null");
            }
        }
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            out.push('[');
            if !items.is_empty() {
                if indent.is_some() {
                    out.push('\n');
                }
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                        if indent.is_some() {
                            out.push('\n');
                        }
                    }
                    if let Some(step) = indent {
                        for _ in 0..(depth + 1) * step {
                            out.push(' ');
                        }
                    }
                    write_value(item, out, indent, depth + 1);
                }
                if let Some(step) = indent {
                    out.push('\n');
                    for _ in 0..depth * step {
                        out.push(' ');
                    }
                }
            }
            out.push(']');
        }
        Value::Object(entries) => {
            out.push('{');
            if !entries.is_empty() {
                if indent.is_some() {
                    out.push('\n');
                }
                for (i, (key, val)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                        if indent.is_some() {
                            out.push('\n');
                        }
                    }
                    if let Some(step) = indent {
                        for _ in 0..(depth + 1) * step {
                            out.push(' ');
                        }
                    }
                    write_string(key, out);
                    out.push(':');
                    if indent.is_some() {
                        out.push(' ');
                    }
                    write_value(val, out, indent, depth + 1);
                }
                if let Some(step) = indent {
                    out.push('\n');
                    for _ in 0..depth * step {
                        out.push(' ');
                    }
                }
            }
            out.push('}');
        }
    }
}

fn format_number(n: f64) -> String {
    if n == 0.0 {
        return "0".to_string();
    }
    let s = format!("{n}");
    if s == "-0" {
        "0".to_string()
    } else {
        s
    }
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_serialize_round_trip() {
        let text = r#"{"name":"bracket","size":[20,10,4.5],"ok":true,"none":null}"#;
        let v = parse(text).unwrap();
        assert_eq!(v.get("name").unwrap().as_str(), Some("bracket"));
        assert_eq!(v.get("size").unwrap().index(2).unwrap().as_f64(), Some(4.5));
        let back = parse(&v.to_string()).unwrap();
        assert_eq!(v, back);
        assert!(v.to_string_pretty().contains("\n  \"name\""));
    }

    #[test]
    fn string_escapes() {
        let v = parse(r#""a\nb\t\"c\"\u0041\uD83D\uDE00""#).unwrap();
        assert_eq!(v.as_str().unwrap(), "a\nb\t\"c\"A😀");
        let s = Value::str("a\n\"b\"");
        assert!(parse(&s.to_string()).is_ok());
    }

    #[test]
    fn rejects_trailing_and_invalid() {
        assert!(parse("{} x").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("{\"a\":}").is_err());
        assert!(parse("NaN").is_err());
        assert!(parse("\"unterminated").is_err());
        assert!(parse("").is_err());
        assert!(parse("1e999").is_err());
    }

    #[test]
    fn limits_are_enforced() {
        let deep = "[".repeat(200) + &"]".repeat(200);
        assert!(parse_with_limits(
            &deep,
            JsonLimits {
                max_depth: 32,
                ..JsonLimits::default()
            }
        )
        .is_err());
        assert!(parse_with_limits(
            "\"abcdef\"",
            JsonLimits {
                max_string: 3,
                ..JsonLimits::default()
            }
        )
        .is_err());
        assert!(parse_with_limits(
            "[1,2,3]",
            JsonLimits {
                max_bytes: 2,
                ..JsonLimits::default()
            }
        )
        .is_err());
    }

    #[test]
    fn deterministic_object_order() {
        let mut o = Value::object();
        o.set("z", Value::num(1.0));
        o.set("a", Value::num(2.0));
        o.set("z", Value::num(3.0));
        assert_eq!(o.to_string(), r#"{"z":3,"a":2}"#);
    }
}
