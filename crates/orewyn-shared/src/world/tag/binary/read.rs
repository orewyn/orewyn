//! Reading network NBT from bytes that are not trusted.

use super::NotACompound;
use crate::world::prelude::{String, Vec};
use crate::world::tag::{Compound, Tag};
use orewyn_nbt::{MAX_DEPTH, decode_string, take, take_array};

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

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], NotACompound> {
        take(&mut self.0, n).map_err(|_| NotACompound)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NotACompound> {
        take_array(&mut self.0).map_err(|_| NotACompound)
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

    /// A plugin can write a longer form of a character than needed.
    fn string(&mut self) -> Result<String, NotACompound> {
        let n = u16::from_be_bytes(self.array()?);
        decode_string(self.take(n.into())?, false).ok_or(NotACompound)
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
            let name = self.string()?;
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

    /// `compounds` compounds, one in the other under the root, around one byte.
    fn nested(compounds: usize) -> Vec<u8> {
        let mut bytes = vec![10];
        for _ in 0..compounds {
            bytes.extend([10, 0, 0]);
        }
        bytes.extend([1, 0, 0, 7]);
        bytes.resize(bytes.len() + compounds + 1, 0);
        bytes
    }

    #[test]
    fn the_depth_limit_counts_every_value_under_the_root() {
        assert!(read(&nested(MAX_DEPTH - 1)).is_ok());
        assert_eq!(read(&nested(MAX_DEPTH)), Err(NotACompound));
    }

    #[test]
    fn longer_forms_of_a_character_are_read_and_bytes_after_it_are_refused() {
        // The string is a zero byte and `a` in two bytes.
        let bytes = [10, 8, 0, 1, b'k', 0, 3, 0, 0xc1, 0xa1, 0];
        let text = read(&bytes).map(|c| c.get("k") == Some(&Tag::String("\0a".into())));
        assert_eq!(text, Ok(true));
        assert_eq!(read(&[10, 0, 0]), Err(NotACompound));
    }
}
