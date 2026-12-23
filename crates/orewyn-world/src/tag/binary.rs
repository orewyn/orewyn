//! The binary form of a [`Compound`]: network NBT, a compound tag with no name. A plugin and the
//! instance exchange item components in it. Strings are Java's modified UTF-8.

use super::{Compound, Tag};
use crate::prelude::{String, ToOwned, Vec};

/// The deepest nesting of compounds and lists that is read.
const MAX_DEPTH: usize = 64;

/// The bytes are not one network NBT compound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the bytes are not a network NBT compound")]
pub struct NotACompound;

/// The network NBT of a compound.
#[must_use]
pub fn write(compound: &Compound) -> Vec<u8> {
    let mut out = vec![10];
    write_compound(compound, &mut out);
    out
}

/// Reads one network NBT compound, which must be all of `bytes`.
///
/// # Errors
///
/// [`NotACompound`] for bytes that are cut short, followed by more, nested too deep or not NBT.
pub fn read(bytes: &[u8]) -> Result<Compound, NotACompound> {
    let mut r = Reader(bytes);
    if r.byte()? != 10 {
        return Err(NotACompound);
    }
    let out = r.compound(0)?;
    if r.0.is_empty() {
        Ok(out)
    } else {
        Err(NotACompound)
    }
}

const fn kind(tag: &Tag) -> u8 {
    match tag {
        Tag::Byte(_) => 1,
        Tag::Short(_) => 2,
        Tag::Int(_) => 3,
        Tag::Long(_) => 4,
        Tag::Float(_) => 5,
        Tag::Double(_) => 6,
        Tag::ByteArray(_) => 7,
        Tag::String(_) => 8,
        Tag::List(_) => 9,
        Tag::Compound(_) => 10,
        Tag::IntArray(_) => 11,
        Tag::LongArray(_) => 12,
    }
}

fn length(n: usize, out: &mut Vec<u8>) {
    out.extend(i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes());
}

/// A string; NBT holds at most 65535 bytes of one, so the rest is cut.
fn write_string(s: &str, out: &mut Vec<u8>) {
    let mut bytes = Vec::with_capacity(s.len());
    for unit in s.encode_utf16() {
        let [high, low] = unit.to_be_bytes();
        let six = |v: u16| 0x80 | (v.to_be_bytes()[1] & 0x3f);
        match unit {
            0x0001..=0x007f => bytes.push(low),
            0x0000 | 0x0080..=0x07ff => {
                bytes.extend([0xc0 | (high << 2) | (low >> 6), six(unit)]);
            }
            _ => bytes.extend([0xe0 | (high >> 4), six(unit >> 6), six(unit)]),
        }
        if bytes.len() > usize::from(u16::MAX) {
            bytes.truncate(usize::from(u16::MAX));
            break;
        }
    }
    out.extend(u16::try_from(bytes.len()).unwrap_or(u16::MAX).to_be_bytes());
    out.extend(bytes);
}

fn write_compound(compound: &Compound, out: &mut Vec<u8>) {
    for (name, value) in compound {
        out.push(kind(value));
        write_string(name, out);
        write_payload(value, out);
    }
    out.push(0);
}

fn write_payload(tag: &Tag, out: &mut Vec<u8>) {
    match tag {
        Tag::Byte(v) => out.extend(v.to_be_bytes()),
        Tag::Short(v) => out.extend(v.to_be_bytes()),
        Tag::Int(v) => out.extend(v.to_be_bytes()),
        Tag::Long(v) => out.extend(v.to_be_bytes()),
        Tag::Float(v) => out.extend(v.to_be_bytes()),
        Tag::Double(v) => out.extend(v.to_be_bytes()),
        Tag::ByteArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|b| b.to_be_bytes()));
        }
        Tag::String(v) => write_string(v, out),
        Tag::List(items) => {
            out.push(items.first().map_or(0, kind));
            length(items.len(), out);
            for item in items {
                write_payload(item, out);
            }
        }
        Tag::Compound(v) => write_compound(v, out),
        Tag::IntArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
        Tag::LongArray(v) => {
            length(v.len(), out);
            out.extend(v.iter().flat_map(|i| i.to_be_bytes()));
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], NotACompound> {
        let (head, rest) = self.0.split_at_checked(n).ok_or(NotACompound)?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NotACompound> {
        let (head, rest) = self.0.split_first_chunk().ok_or(NotACompound)?;
        self.0 = rest;
        Ok(*head)
    }

    fn byte(&mut self) -> Result<u8, NotACompound> {
        Ok(self.array::<1>()?[0])
    }

    /// A length of items of `each` bytes or more, so a forged one allocates nothing.
    fn length(&mut self, each: usize) -> Result<usize, NotACompound> {
        let n = usize::try_from(i32::from_be_bytes(self.array()?)).map_err(|_| NotACompound)?;
        if n.saturating_mul(each) > self.0.len() {
            return Err(NotACompound);
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String, NotACompound> {
        let n = u16::from_be_bytes(self.array()?);
        let bytes = self.take(n.into())?;
        let mut units = Vec::with_capacity(bytes.len());
        let mut rest = Self(bytes);
        while !rest.0.is_empty() {
            let first = rest.byte()?;
            let mut more = |high: u16| {
                let next = rest.byte()?;
                if next & 0xc0 == 0x80 {
                    Ok((high << 6) | u16::from(next & 0x3f))
                } else {
                    Err(NotACompound)
                }
            };
            units.push(match first {
                0x00..=0x7f => u16::from(first),
                0xc0..=0xdf => more(u16::from(first & 0x1f))?,
                0xe0..=0xef => {
                    let high = more(u16::from(first & 0x0f))?;
                    more(high)?
                }
                _ => return Err(NotACompound),
            });
        }
        String::from_utf16(&units).map_err(|_| NotACompound)
    }

    fn many<T>(
        &mut self,
        each: usize,
        mut one: impl FnMut(&mut Self) -> Result<T, NotACompound>,
    ) -> Result<Vec<T>, NotACompound> {
        let n = self.length(each)?;
        (0..n).map(|_| one(self)).collect()
    }

    fn compound(&mut self, depth: usize) -> Result<Compound, NotACompound> {
        let mut out = Compound::new();
        loop {
            let kind = self.byte()?;
            if kind == 0 {
                return Ok(out);
            }
            let name = self.string()?.to_owned();
            out.insert(name, self.payload(kind, depth + 1)?);
        }
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Result<Tag, NotACompound> {
        if depth > MAX_DEPTH {
            return Err(NotACompound);
        }
        Ok(match kind {
            1 => Tag::Byte(i8::from_be_bytes(self.array()?)),
            2 => Tag::Short(i16::from_be_bytes(self.array()?)),
            3 => Tag::Int(i32::from_be_bytes(self.array()?)),
            4 => Tag::Long(i64::from_be_bytes(self.array()?)),
            5 => Tag::Float(f32::from_be_bytes(self.array()?)),
            6 => Tag::Double(f64::from_be_bytes(self.array()?)),
            7 => Tag::ByteArray(self.many(1, |r| Ok(i8::from_be_bytes(r.array()?)))?),
            8 => Tag::String(self.string()?),
            9 => {
                let of = self.byte()?;
                // A list of end tags holds nothing.
                Tag::List(self.many(usize::from(of != 0), |r| r.payload(of, depth + 1))?)
            }
            10 => Tag::Compound(self.compound(depth)?),
            11 => Tag::IntArray(self.many(4, |r| Ok(i32::from_be_bytes(r.array()?)))?),
            12 => Tag::LongArray(self.many(8, |r| Ok(i64::from_be_bytes(r.array()?)))?),
            _ => return Err(NotACompound),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_compound_of_every_type_reads_back() {
        let compound = Compound::from([
            ("b".to_owned(), Tag::Byte(-1)),
            ("s".to_owned(), Tag::String("a\0é€😀".to_owned())),
            ("l".to_owned(), Tag::List(vec![Tag::Float(1.5)])),
            ("empty".to_owned(), Tag::List(Vec::new())),
            ("c".to_owned(), Tag::Compound(Compound::new())),
            ("ba".to_owned(), Tag::ByteArray(vec![1, -2])),
            ("ia".to_owned(), Tag::IntArray(vec![3])),
            ("la".to_owned(), Tag::LongArray(vec![4])),
            ("sh".to_owned(), Tag::Short(5)),
            ("i".to_owned(), Tag::Int(6)),
            ("lo".to_owned(), Tag::Long(7)),
            ("d".to_owned(), Tag::Double(8.0)),
        ]);
        assert_eq!(read(&write(&compound)), Ok(compound));
    }

    proptest! {
        #[test]
        fn any_bytes_read_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..200)) {
            let _ = read(&bytes);
        }
    }
}
