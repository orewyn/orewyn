//! Reading network NBT from bytes that are not trusted.

use super::NotACompound;
use crate::world::prelude::{String, Vec};
use crate::world::tag::{Compound, Tag};

/// The deepest nesting of compounds and lists that is read, as deep as the instance takes.
const MAX_DEPTH: usize = 512;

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
