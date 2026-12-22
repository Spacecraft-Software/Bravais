// SPDX-License-Identifier: GPL-3.0-or-later
//
// Records for a person: a table, or in accessible mode one `field: value` per
// line, since alignment says nothing through speech (Standard §18.2.2).

use std::fmt::Write as _;

use serde_json::Value;
use unicode_width::UnicodeWidthStr;

use crate::output::{clean, Out};
use crate::theme::Role;

/// A value as a table cell. Control characters are replaced: names come from
/// files any application can write.
pub fn cell(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(b)) => (if *b { "yes" } else { "no" }).to_owned(),
        Some(Value::String(s)) => clean(s),
        Some(Value::Array(items)) => items
            .iter()
            .map(|v| cell(Some(v)))
            .collect::<Vec<_>>()
            .join(" "),
        Some(other) => other.to_string(),
    }
}

/// `text` filled with spaces to `width` terminal columns.
pub fn pad(text: &str, width: usize) -> String {
    let fill = width.saturating_sub(text.width());
    format!("{text}{}", " ".repeat(fill))
}

/// The colour of a cell. The word itself says the same.
pub fn role(text: &str) -> Role {
    match text {
        "keep" | "visible" | "yes" | "set" => Role::Success,
        "undecided" | "no" | "unset" | "missing" => Role::Warning,
        _ => Role::Foreground,
    }
}

/// Render `records` with these columns, each ending in a newline.
pub fn render(records: &[Value], columns: &[&str], out: Out) -> String {
    if records.is_empty() {
        return String::new();
    }
    let mut text = String::new();
    if out.accessible {
        for (i, r) in records.iter().enumerate() {
            if i > 0 {
                text.push('\n');
            }
            for c in columns {
                let value = cell(r.get(*c));
                if !value.is_empty() {
                    let _ = writeln!(text, "{c}: {value}");
                }
            }
        }
        return text;
    }
    let rows: Vec<Vec<String>> = records
        .iter()
        .map(|r| columns.iter().map(|c| cell(r.get(*c))).collect())
        .collect();
    let widths: Vec<usize> = columns
        .iter()
        .enumerate()
        .map(|(i, c)| {
            rows.iter()
                .filter_map(|r| r.get(i))
                .map(|t| t.width())
                .fold(c.width(), usize::max)
        })
        .collect();
    let line = |cells: Vec<String>, gap: &str| cells.join(&out.paint(Role::Structure, gap)) + "\n";
    text.push_str(&line(
        columns
            .iter()
            .zip(&widths)
            .map(|(c, w)| out.paint(Role::Structure, &pad(c, *w)))
            .collect(),
        " │ ",
    ));
    text.push_str(&line(
        widths
            .iter()
            .map(|w| out.paint(Role::Structure, &"─".repeat(*w)))
            .collect(),
        "─┼─",
    ));
    let last = widths.len().saturating_sub(1);
    for row in rows {
        let cells = row
            .iter()
            .zip(&widths)
            .enumerate()
            .map(|(i, (t, w))| {
                let shown = if i == last { t.clone() } else { pad(t, *w) };
                out.paint(role(t), &shown)
            })
            .collect();
        text.push_str(&line(cells, " │ "));
    }
    text
}
