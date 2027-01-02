//! One value of stored NBT, found without building the others.

use alloc::vec::Vec;

use crate::{MAX_DEPTH, tag, take, take_array};

/// A list or compound that is being passed over.
enum Open {
    List { element: u8, remaining: u32 },
    Compound,
}

/// The long `name` at the top of the NBT that [`super::read_unnamed`] reads, found without
/// allocating for the values before it. `None` when it is not there, is not a long, or the
/// input before it is malformed.
#[must_use]
pub fn find_long(mut input: &[u8], name: &str) -> Option<i64> {
    let input = &mut input;
    if take_array::<1>(input).ok()? != [tag::COMPOUND] {
        return None;
    }
    loop {
        let [kind] = take_array::<1>(input).ok()?;
        if kind == tag::END {
            return None;
        }
        if short_string(input)? == name.as_bytes() {
            let long = (kind == tag::LONG).then(|| take_array(input).ok());
            return long.flatten().map(i64::from_be_bytes);
        }
        skip(kind, input)?;
    }
}

/// The bytes of a string: its length in two bytes, then the text.
fn short_string<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let length = u16::from_be_bytes(take_array(input).ok()?);
    take(input, length.into()).ok()
}

/// Passes over one payload, without recursion.
fn skip(kind: u8, input: &mut &[u8]) -> Option<()> {
    let mut stack = Vec::new();
    let mut next = kind;
    loop {
        match next {
            tag::LIST => {
                let [element] = take_array::<1>(input).ok()?;
                let remaining = u32::from_be_bytes(take_array(input).ok()?);
                stack.push(Open::List { element, remaining });
            }
            tag::COMPOUND => stack.push(Open::Compound),
            other => skip_leaf(other, input)?,
        }
        if stack.len() > MAX_DEPTH {
            return None;
        }
        // The next child of the innermost open value, closing those that have none left.
        next = loop {
            match stack.last_mut() {
                None => return Some(()),
                Some(Open::List { element, remaining }) if *remaining > 0 => {
                    // A list of end tags holds nothing, whatever it says.
                    if *element == tag::END {
                        return None;
                    }
                    *remaining -= 1;
                    break *element;
                }
                Some(Open::Compound) => {
                    let [child] = take_array::<1>(input).ok()?;
                    if child != tag::END {
                        short_string(input)?;
                        break child;
                    }
                }
                Some(Open::List { .. }) => {}
            }
            stack.pop();
        };
    }
}

/// Passes over a payload that holds no other values.
fn skip_leaf(kind: u8, input: &mut &[u8]) -> Option<()> {
    let bytes = match kind {
        tag::BYTE => 1,
        tag::SHORT => 2,
        tag::INT | tag::FLOAT => 4,
        tag::LONG | tag::DOUBLE => 8,
        tag::STRING => return short_string(input).map(drop),
        tag::BYTE_ARRAY => array_bytes(input, 1)?,
        tag::INT_ARRAY => array_bytes(input, 4)?,
        tag::LONG_ARRAY => array_bytes(input, 8)?,
        _ => return None,
    };
    take(input, bytes).ok().map(drop)
}

/// The size of an array's elements, which its length precedes.
fn array_bytes(input: &mut &[u8], each: usize) -> Option<usize> {
    let length = u32::from_be_bytes(take_array(input).ok()?);
    usize::try_from(length).ok()?.checked_mul(each)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{Compound, Tag, write_unnamed};

    #[test]
    fn a_long_behind_other_values_is_found() {
        let inner = Tag::Compound(Compound::from([("time".into(), Tag::Long(1))]));
        let compound = Compound::from([
            ("a byte".into(), Tag::Byte(1)),
            ("b text".into(), Tag::String("time".into())),
            ("c bytes".into(), Tag::ByteArray(alloc::vec![1, 2])),
            ("d ints".into(), Tag::IntArray(alloc::vec![1])),
            ("e longs".into(), Tag::LongArray(alloc::vec![1])),
            (
                "f list".into(),
                Tag::List(alloc::vec![Tag::Long(1), Tag::Long(2)]),
            ),
            ("g inner".into(), inner),
            ("time".into(), Tag::Long(42)),
        ]);
        let out = write_unnamed(&compound);
        assert_eq!(find_long(&out, "time"), Some(42));
        assert_eq!(find_long(&out, "a byte"), None);
        assert_eq!(find_long(&out, "other"), None);
        // Cut short, before the last byte of the value.
        for end in 0..out.len() - 1 {
            assert_eq!(find_long(&out[..end], "time"), None);
        }
    }
}
