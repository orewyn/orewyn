//! The text of a tag.

use std::fmt::Write as _;

use super::bare;
use crate::protocol::nbt::Nbt;

/// The text of a tag.
#[must_use]
pub fn write(nbt: &Nbt) -> String {
    let mut out = String::new();
    push(&mut out, nbt);
    out
}

fn quoted(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
}

fn joined<T>(
    out: &mut String,
    items: impl IntoIterator<Item = T>,
    mut one: impl FnMut(&mut String, T),
) {
    for (at, item) in items.into_iter().enumerate() {
        if at > 0 {
            out.push(',');
        }
        one(out, item);
    }
}

fn push(out: &mut String, nbt: &Nbt) {
    // Writing into a `String` cannot fail.
    let _ = match nbt {
        Nbt::Byte(v) => write!(out, "{v}b"),
        Nbt::Short(v) => write!(out, "{v}s"),
        Nbt::Int(v) => write!(out, "{v}"),
        Nbt::Long(v) => write!(out, "{v}L"),
        Nbt::Float(v) => write!(out, "{v:?}f"),
        Nbt::Double(v) => write!(out, "{v:?}d"),
        Nbt::String(s) => {
            quoted(out, s);
            Ok(())
        }
        Nbt::ByteArray(items) => {
            out.push_str("[B;");
            joined(out, items, |o, v| push(o, &Nbt::Byte(*v)));
            out.write_char(']')
        }
        Nbt::IntArray(items) => {
            out.push_str("[I;");
            joined(out, items, |o, v| push(o, &Nbt::Int(*v)));
            out.write_char(']')
        }
        Nbt::LongArray(items) => {
            out.push_str("[L;");
            joined(out, items, |o, v| push(o, &Nbt::Long(*v)));
            out.write_char(']')
        }
        Nbt::List(list) => {
            out.push('[');
            joined(out, list.items(), push);
            out.write_char(']')
        }
        Nbt::Compound(c) => {
            out.push('{');
            joined(out, c.iter(), |o, (key, value)| {
                if !key.is_empty() && key.chars().all(bare) {
                    o.push_str(key);
                } else {
                    quoted(o, key);
                }
                o.push(':');
                push(o, value);
            });
            out.write_char('}')
        }
    };
}
