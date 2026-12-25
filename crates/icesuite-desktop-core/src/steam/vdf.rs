// SPDX-License-Identifier: LGPL-2.1-or-later
//! Steam's binary VDF (`shortcuts.vdf`), read and written exactly as the Python helper does.
//!
//! Types: `0x00` map, `0x01` NUL-terminated string, `0x02` little-endian int32, `0x07` uint64 (read only),
//! `0x08` end of map. Keys and strings are NUL-terminated UTF-8; invalid bytes become U+FFFD, as Python's
//! `decode('utf-8', 'replace')`. Maps keep insertion order and behave like Python dicts: assigning an existing
//! key keeps its place, a new key goes to the end.

use std::fmt;

/// A VDF value. Integers are kept wide, as Python's are; writing checks the int32 range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// A nested map.
    Map(Map),
    /// A string.
    Str(String),
    /// An integer (from `0x02` or `0x07`, or set by the port).
    Int(i128),
}

impl Value {
    /// The map, if this is one.
    pub fn as_map(&self) -> Option<&Map> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }

    /// The map, mutably, if this is one.
    pub fn as_map_mut(&mut self) -> Option<&mut Map> {
        match self {
            Value::Map(m) => Some(m),
            _ => None,
        }
    }

    /// Python's `type(v).__name__`, for error messages.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Map(_) => "dict",
            Value::Str(_) => "str",
            Value::Int(_) => "int",
        }
    }
}

/// An ordered map with Python dict semantics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Map(pub Vec<(String, Value)>);

impl Map {
    /// An empty map.
    pub fn new() -> Self {
        Self(Vec::new())
    }

    /// The value for `key`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// The value for `key`, mutably.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.0.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// `d[key] = value`: replaces in place, or appends.
    pub fn set(&mut self, key: &str, value: Value) {
        match self.get_mut(key) {
            Some(v) => *v = value,
            None => self.0.push((key.to_string(), value)),
        }
    }

    /// `d.pop(key)`.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        let i = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(i).1)
    }

    /// `d.setdefault(key, value)`, returning the value in the map.
    pub fn setdefault(&mut self, key: &str, value: Value) -> &mut Value {
        let i = match self.0.iter().position(|(k, _)| k == key) {
            Some(i) => i,
            None => {
                self.0.push((key.to_string(), value));
                self.0.len() - 1
            }
        };
        &mut self.0[i].1
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the map is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The keys, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(k, _)| k.as_str())
    }

    /// The values, in order.
    pub fn values(&self) -> impl Iterator<Item = &Value> {
        self.0.iter().map(|(_, v)| v)
    }
}

/// A file that can't be read or written as the helper would (the helper stops with a traceback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VdfError(pub String);

impl fmt::Display for VdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn cstr(buf: &[u8], i: usize) -> Result<(String, usize), VdfError> {
    let rest = buf.get(i..).ok_or_else(|| VdfError("truncated".into()))?;
    let n = rest
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| VdfError("subsection not found".into()))?;
    Ok((String::from_utf8_lossy(&rest[..n]).into_owned(), i + n + 1))
}

fn parse_map(buf: &[u8], mut i: usize, depth: usize) -> Result<(Map, usize), VdfError> {
    if depth > 512 {
        return Err(VdfError("maximum recursion depth exceeded".into()));
    }
    let mut out = Map::new();
    loop {
        let tpos = i;
        let t = *buf
            .get(i)
            .ok_or_else(|| VdfError("index out of range".into()))?;
        i += 1;
        if t == 0x08 {
            return Ok((out, i));
        }
        let (key, j) = cstr(buf, i)?;
        i = j;
        let v = match t {
            0x00 => {
                let (m, j) = parse_map(buf, i, depth + 1)?;
                i = j;
                Value::Map(m)
            }
            0x01 => {
                let (s, j) = cstr(buf, i)?;
                i = j;
                Value::Str(s)
            }
            0x02 => {
                let b: [u8; 4] = buf
                    .get(i..i + 4)
                    .and_then(|s| s.try_into().ok())
                    .ok_or_else(|| {
                        VdfError("unpack_from requires a buffer of at least 4 bytes".into())
                    })?;
                i += 4;
                Value::Int(i32::from_le_bytes(b).into())
            }
            0x07 => {
                let b: [u8; 8] = buf
                    .get(i..i + 8)
                    .and_then(|s| s.try_into().ok())
                    .ok_or_else(|| {
                        VdfError("unpack_from requires a buffer of at least 8 bytes".into())
                    })?;
                i += 8;
                Value::Int(u64::from_le_bytes(b).into())
            }
            _ => {
                return Err(VdfError(format!(
                    "unknown VDF type 0x{t:02x} at byte {tpos}"
                )));
            }
        };
        // Python's dict: a repeated key keeps the first place and the last value.
        out.set(&key, v);
    }
}

/// `vdf_load`: an empty file is `{"shortcuts": {}}`; otherwise the root map (anything after its end byte
/// is ignored, as Steam's own trailing `0x08` is).
pub fn load(buf: &[u8]) -> Result<Map, VdfError> {
    if buf.is_empty() {
        let mut m = Map::new();
        m.set("shortcuts", Value::Map(Map::new()));
        return Ok(m);
    }
    Ok(parse_map(buf, 0, 0)?.0)
}

fn dump_map(d: &Map, out: &mut Vec<u8>) -> Result<(), VdfError> {
    for (k, v) in &d.0 {
        match v {
            Value::Map(m) => {
                out.push(0x00);
                out.extend_from_slice(k.as_bytes());
                out.push(0);
                dump_map(m, out)?;
            }
            Value::Int(n) => {
                let mut n = *n;
                if n > 0x7fff_ffff && n <= 0xffff_ffff {
                    n -= 1 << 32;
                }
                let n = i32::try_from(n).map_err(|_| {
                    VdfError("'i' format requires -2147483648 <= number <= 2147483647".into())
                })?;
                out.push(0x02);
                out.extend_from_slice(k.as_bytes());
                out.push(0);
                out.extend_from_slice(&n.to_le_bytes());
            }
            Value::Str(s) => {
                out.push(0x01);
                out.extend_from_slice(k.as_bytes());
                out.push(0);
                out.extend_from_slice(s.as_bytes());
                out.push(0);
            }
        }
    }
    out.push(0x08);
    Ok(())
}

/// `vdf_dump`: the root map's entries and its end byte.
pub fn dump(d: &Map) -> Result<Vec<u8>, VdfError> {
    let mut out = Vec::new();
    dump_map(d, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_order_and_types() {
        let mut inner = Map::new();
        inner.set("appid", Value::Int(-5));
        inner.set("AppName", Value::Str("Ice".into()));
        let mut sc = Map::new();
        sc.set("0", Value::Map(inner));
        let mut root = Map::new();
        root.set("shortcuts", Value::Map(sc));
        let b = dump(&root).unwrap();
        assert_eq!(
            b,
            b"\x00shortcuts\x00\x000\x00\x02appid\x00\xfb\xff\xff\xff\x01AppName\x00Ice\x00\x08\x08\x08"
        );
        assert_eq!(load(&b).unwrap(), root);
    }

    #[test]
    fn unsigned_ids_are_written_signed() {
        let mut m = Map::new();
        m.set("appid", Value::Int(0x8000_0001));
        assert_eq!(dump(&m).unwrap(), b"\x02appid\x00\x01\x00\x00\x80\x08");
        m.set("appid", Value::Int(1 << 33));
        assert!(dump(&m).is_err());
    }

    #[test]
    fn empty_file_and_errors() {
        assert_eq!(
            load(b"").unwrap().get("shortcuts"),
            Some(&Value::Map(Map::new()))
        );
        assert!(load(b"\x00shortcuts\x00").is_err());
        assert!(load(b"\x05x\x00").is_err());
        assert!(load(b"\x02x\x00\x01").is_err());
    }

    #[test]
    fn uint64_and_bad_utf8() {
        let b = b"\x07big\x00\x7b\x00\x00\x00\x00\x00\x00\x00\x01s\x00\xff\xfeok\x00\x08";
        let m = load(b).unwrap();
        assert_eq!(m.get("big"), Some(&Value::Int(123)));
        assert_eq!(m.get("s"), Some(&Value::Str("\u{fffd}\u{fffd}ok".into())));
        assert_eq!(
            dump(&m).unwrap(),
            b"\x02big\x00\x7b\x00\x00\x00\x01s\x00\xef\xbf\xbd\xef\xbf\xbdok\x00\x08"
        );
    }

    #[test]
    fn dict_semantics() {
        let mut m = Map::new();
        m.set("a", Value::Int(1));
        m.set("b", Value::Int(2));
        m.set("a", Value::Int(3));
        assert_eq!(m.keys().collect::<Vec<_>>(), ["a", "b"]);
        m.setdefault("b", Value::Int(9));
        m.setdefault("c", Value::Int(4));
        assert_eq!(m.get("b"), Some(&Value::Int(2)));
        assert_eq!(m.remove("a"), Some(Value::Int(3)));
        assert_eq!(m.keys().collect::<Vec<_>>(), ["b", "c"]);
    }
}
