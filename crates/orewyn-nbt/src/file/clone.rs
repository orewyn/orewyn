//! [`Clone`] for [`Tag`] with an explicit stack: the derived one takes more than half of a
//! plugin's stack at the full depth.

use alloc::collections::btree_map;
use alloc::string::String;
use alloc::vec::Vec;
use core::slice;

use super::{Compound, Tag};

/// A list or compound that is being copied.
enum Open<'a> {
    List(slice::Iter<'a, Tag>, Vec<Tag>),
    Compound {
        rest: btree_map::Iter<'a, String, Tag>,
        copy: Compound,
        /// The name of the value that is being copied.
        name: String,
    },
}

impl<'a> Open<'a> {
    fn next(&mut self) -> Option<&'a Tag> {
        match self {
            Self::List(rest, _) => rest.next(),
            Self::Compound { rest, name, .. } => rest.next().map(|(n, value)| {
                name.clone_from(n);
                value
            }),
        }
    }

    fn push(&mut self, value: Tag) {
        match self {
            Self::List(_, copy) => copy.push(value),
            Self::Compound { copy, name, .. } => {
                copy.insert(core::mem::take(name), value);
            }
        }
    }

    fn close(self) -> Tag {
        match self {
            Self::List(_, copy) => Tag::List(copy),
            Self::Compound { copy, .. } => Tag::Compound(copy),
        }
    }
}

/// A copy of a value that holds no other, or what is to copy of one that does.
fn start(value: &Tag) -> Result<Tag, Open<'_>> {
    Ok(match value {
        Tag::Byte(v) => Tag::Byte(*v),
        Tag::Short(v) => Tag::Short(*v),
        Tag::Int(v) => Tag::Int(*v),
        Tag::Long(v) => Tag::Long(*v),
        Tag::Float(v) => Tag::Float(*v),
        Tag::Double(v) => Tag::Double(*v),
        Tag::ByteArray(v) => Tag::ByteArray(v.clone()),
        Tag::String(v) => Tag::String(v.clone()),
        Tag::IntArray(v) => Tag::IntArray(v.clone()),
        Tag::LongArray(v) => Tag::LongArray(v.clone()),
        Tag::List(items) => {
            let copy = Vec::with_capacity(items.len());
            return Err(Open::List(items.iter(), copy));
        }
        Tag::Compound(entries) => {
            return Err(Open::Compound {
                rest: entries.iter(),
                copy: Compound::new(),
                name: String::new(),
            });
        }
    })
}

impl Clone for Tag {
    fn clone(&self) -> Self {
        let mut stack = match start(self) {
            Ok(copy) => return copy,
            Err(open) => alloc::vec![open],
        };
        while let Some(open) = stack.last_mut() {
            if let Some(value) = open.next() {
                match start(value) {
                    Ok(copy) => open.push(copy),
                    Err(inner) => stack.push(inner),
                }
            } else if let Some(done) = stack.pop().map(Open::close) {
                match stack.last_mut() {
                    Some(parent) => parent.push(done),
                    None => return done,
                }
            }
        }
        // The loop returns when the root closes.
        Tag::List(Vec::new())
    }
}
