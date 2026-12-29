//! Writing a [`Tag`]. Nesting uses an explicit stack, so that a value of the full depth takes
//! little of a plugin's stack.

use alloc::collections::btree_map;
use alloc::string::String;
use alloc::vec::Vec;
use core::slice;

use super::{Compound, Tag};
use crate::{tag, write_length, write_string};

/// Writes `root` as the root of a file: a compound with an empty name. Names and strings are
/// cut between characters at 65535 bytes, the most that NBT holds.
#[must_use]
pub fn write(root: &Compound) -> Vec<u8> {
    let mut out = alloc::vec![tag::COMPOUND, 0, 0];
    entries(root, &mut out);
    out
}

/// Writes `root` in the network form: a compound tag with no name.
#[must_use]
pub fn write_unnamed(root: &Compound) -> Vec<u8> {
    let mut out = alloc::vec![tag::COMPOUND];
    entries(root, &mut out);
    out
}

/// The tag type ID.
fn kind(value: &Tag) -> u8 {
    match value {
        Tag::Byte(_) => tag::BYTE,
        Tag::Short(_) => tag::SHORT,
        Tag::Int(_) => tag::INT,
        Tag::Long(_) => tag::LONG,
        Tag::Float(_) => tag::FLOAT,
        Tag::Double(_) => tag::DOUBLE,
        Tag::ByteArray(_) => tag::BYTE_ARRAY,
        Tag::String(_) => tag::STRING,
        Tag::List(_) => tag::LIST,
        Tag::Compound(_) => tag::COMPOUND,
        Tag::IntArray(_) => tag::INT_ARRAY,
        Tag::LongArray(_) => tag::LONG_ARRAY,
    }
}

/// The type ID that a list of `items` is written with. It is the type of its items. It is a
/// compound if they differ, and the end tag if there is no item.
#[must_use]
pub fn element_type(items: &[Tag]) -> u8 {
    let mut kinds = items.iter().map(kind);
    let first = kinds.next().unwrap_or(tag::END);
    if kinds.all(|k| k == first) {
        first
    } else {
        tag::COMPOUND
    }
}

/// Whether vanilla writes `item` of a list of the type `element` in a wrapper: a compound
/// with the item under an empty name. A compound that looks like a wrapper gets one too, so
/// that it reads back as it was.
#[must_use]
pub fn is_wrapped(element: u8, item: &Tag) -> bool {
    let plain = matches!(item, Tag::Compound(c) if c.len() != 1 || !c.contains_key(""));
    element == tag::COMPOUND && !plain
}

/// What is left to write of a list or compound.
enum Open<'a> {
    List(u8, slice::Iter<'a, Tag>),
    Compound(btree_map::Iter<'a, String, Tag>),
    /// The end of the wrapper around a list item.
    Wrapper,
}

/// The entries of the root and its end tag.
fn entries(root: &Compound, out: &mut Vec<u8>) {
    let mut stack = alloc::vec![Open::Compound(root.iter())];
    while let Some(open) = stack.last_mut() {
        let value = match open {
            Open::Compound(rest) => rest.next().map(|(name, value)| {
                out.push(kind(value));
                write_string(name, out);
                value
            }),
            Open::List(element, rest) => {
                let element = *element;
                rest.next().inspect(|item| {
                    if is_wrapped(element, item) {
                        // The type of the item and its empty name.
                        out.extend([kind(item), 0, 0]);
                        stack.push(Open::Wrapper);
                    }
                })
            }
            Open::Wrapper => None,
        };
        match value {
            Some(value) => stack.extend(head(value, out)),
            None => {
                if !matches!(stack.pop(), Some(Open::List(..))) {
                    out.push(tag::END);
                }
            }
        }
    }
}

/// Writes a value without its type and name, or for a list or compound what comes before its
/// values, and returns those.
fn head<'a>(value: &'a Tag, out: &mut Vec<u8>) -> Option<Open<'a>> {
    match value {
        Tag::Byte(v) => out.extend(v.to_be_bytes()),
        Tag::Short(v) => out.extend(v.to_be_bytes()),
        Tag::Int(v) => out.extend(v.to_be_bytes()),
        Tag::Long(v) => out.extend(v.to_be_bytes()),
        Tag::Float(v) => out.extend(v.to_be_bytes()),
        Tag::Double(v) => out.extend(v.to_be_bytes()),
        Tag::ByteArray(v) => {
            write_length(v.len(), out);
            out.extend(v.iter().map(|b| b.cast_unsigned()));
        }
        Tag::String(s) => write_string(s, out),
        Tag::List(items) => {
            let element = element_type(items);
            out.push(element);
            write_length(items.len(), out);
            return Some(Open::List(element, items.iter()));
        }
        Tag::Compound(c) => return Some(Open::Compound(c.iter())),
        Tag::IntArray(v) => {
            write_length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
        Tag::LongArray(v) => {
            write_length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
    }
    None
}
