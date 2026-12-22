// SPDX-License-Identifier: GPL-3.0-or-later
//
// Payload shaping for the machine formats (CLI Standard §3): `--fields`
// trimming, the record view behind `jsonl` and `csv`, and a small YAML writer.
//
// All of it works on `serde_json::Value`, so no command knows about formats:
// a command builds its data once and `Out::emit` renders it. YAML is written by
// hand because JSON scalars map onto YAML 1.2 one for one and a parser crate
// would add a dependency to a tool that only ever writes.

use std::fmt::Write as _;

use serde_json::Value;

/// Keep only the named fields. An object holding arrays of records (the shape
/// of `disk report`) is trimmed inside those arrays; any other object is
/// trimmed at its own top level.
pub fn keep_fields(data: &mut Value, fields: &[String]) {
    match data {
        Value::Array(items) => {
            for item in items {
                keep_fields(item, fields);
            }
        }
        Value::Object(map) => {
            let has_record_array = map
                .values()
                .any(|v| matches!(v, Value::Array(a) if a.iter().any(Value::is_object)));
            if has_record_array {
                for v in map.values_mut() {
                    if v.is_array() {
                        keep_fields(v, fields);
                    }
                }
            } else {
                map.retain(|k, _| fields.iter().any(|f| f == k));
            }
        }
        _ => {}
    }
}

/// The records of a payload: the array itself, the single array inside an
/// object, or the object as one record.
pub fn records(data: &Value) -> Vec<Value> {
    match data {
        Value::Array(a) => a.clone(),
        Value::Object(map) => {
            let mut arrays = map.values().filter(|v| v.is_array());
            match (arrays.next(), arrays.next()) {
                (Some(Value::Array(a)), None) => a.clone(),
                _ => vec![data.clone()],
            }
        }
        other => vec![other.clone()],
    }
}

fn cell(v: &Value) -> String {
    let raw = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw
    }
}

/// RFC 4180 CSV from flat records; the header is the first record's keys.
pub fn csv(records: &[Value]) -> String {
    let Some(Value::Object(first)) = records.first() else {
        return records.iter().fold(String::new(), |mut o, r| {
            let _ = writeln!(o, "{}", cell(r));
            o
        });
    };
    let keys: Vec<&String> = first.keys().collect();
    let mut out = keys
        .iter()
        .map(|k| cell(&Value::from(k.as_str())))
        .collect::<Vec<_>>()
        .join(",");
    out.push('\n');
    for r in records {
        let row = keys
            .iter()
            .map(|k| cell(r.get(k.as_str()).unwrap_or(&Value::Null)))
            .collect::<Vec<_>>()
            .join(",");
        out.push_str(&row);
        out.push('\n');
    }
    out
}

fn scalar(v: &Value) -> String {
    match v {
        Value::String(s) => {
            let plain = !s.is_empty()
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-./".contains(c))
                && !matches!(
                    s.as_str(),
                    "true" | "false" | "null" | "yes" | "no" | "on" | "off"
                )
                && s.parse::<f64>().is_err();
            if plain {
                s.clone()
            } else {
                // A JSON string is a valid YAML double-quoted scalar.
                Value::String(s.clone()).to_string()
            }
        }
        Value::Null => "null".to_owned(),
        other => other.to_string(),
    }
}

fn yaml_into(v: &Value, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    match v {
        Value::Object(map) if !map.is_empty() => {
            for (k, val) in map {
                let _ = write!(out, "{pad}{}:", scalar(&Value::from(k.as_str())));
                nested(val, indent, out);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for item in items {
                let _ = write!(out, "{pad}-");
                nested(item, indent, out);
            }
        }
        other => {
            let _ = writeln!(out, "{pad}{}", leaf(other));
        }
    }
}

fn leaf(v: &Value) -> String {
    match v {
        Value::Object(_) => "{}".to_owned(),
        Value::Array(_) => "[]".to_owned(),
        other => scalar(other),
    }
}

fn nested(val: &Value, indent: usize, out: &mut String) {
    match val {
        Value::Object(m) if !m.is_empty() => {
            out.push('\n');
            yaml_into(val, indent + 2, out);
        }
        Value::Array(a) if !a.is_empty() => {
            out.push('\n');
            yaml_into(val, indent + 2, out);
        }
        other => {
            let _ = writeln!(out, " {}", leaf(other));
        }
    }
}

/// Block-style YAML for a value.
pub fn yaml(v: &Value) -> String {
    let mut out = String::new();
    yaml_into(v, 0, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fields_trim_records_inside_an_object() {
        let mut d = json!({"mounts":[{"path":"/nix","total_bytes":1,"used_percent":2}]});
        keep_fields(&mut d, &["path".to_owned()]);
        assert_eq!(d, json!({"mounts":[{"path":"/nix"}]}));
    }

    #[test]
    fn fields_trim_a_plain_object() {
        let mut d = json!({"a":1,"b":2});
        keep_fields(&mut d, &["b".to_owned()]);
        assert_eq!(d, json!({"b":2}));
    }

    #[test]
    fn records_unwrap_the_single_array() {
        assert_eq!(records(&json!({"mounts":[1,2]})), vec![json!(1), json!(2)]);
        assert_eq!(records(&json!({"a":1})), vec![json!({"a":1})]);
    }

    #[test]
    fn csv_quotes_and_pads_missing_keys() {
        let r = vec![json!({"p":"a,b","n":1}), json!({"p":"c"})];
        assert_eq!(csv(&r), "n,p\n1,\"a,b\"\n,c\n");
    }

    #[test]
    fn yaml_nests_and_quotes() {
        let v = json!({"data":{"mounts":[{"path":"/nix","free":true}],"note":"a: b"}});
        assert_eq!(
            yaml(&v),
            "data:\n  mounts:\n    -\n      free: true\n      path: /nix\n  note: \"a: b\"\n"
        );
    }
}
