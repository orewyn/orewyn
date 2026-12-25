//! Binary NBT (big-endian, Java edition): a small reader and writer, and the gzip wrapper
//! ([`gzip`]) that files of it usually have. The readers of [`crate::schematic`] and
//! [`crate::structure_file`] are built on it, and so can a reader of another format be.
//!
//! ```
//! use orewyn_shared::nbt::{self, Tag, gzip};
//!
//! let root = Tag::Compound(vec![("DataVersion".into(), Tag::Int(4790))]);
//! let mut bytes = Vec::new();
//! nbt::write(&root, &mut bytes);
//! let file = gzip::deflate(&bytes);
//! assert_eq!(nbt::read(&gzip::inflate(&file, 1 << 20)?)?, root);
//! # Ok::<(), orewyn_shared::nbt::Error>(())
//! ```

use alloc::string::String;
use alloc::vec::Vec;

pub mod gzip;
mod write;

pub use write::{write, write_payload};

#[cfg(test)]
mod tests;

/// Why NBT, or its gzip wrapper, could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The gzip wrapper or the deflate data is bad.
    Gzip(&'static str),
    /// The NBT is bad.
    Nbt(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Gzip(why) | Self::Nbt(why) => write!(f, "the NBT is not valid: {why}"),
        }
    }
}

impl core::error::Error for Error {}

/// The deepest nesting of compounds and lists read.
pub const MAX_DEPTH: usize = 32;

/// One NBT value.
#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    /// A signed byte, also how a boolean is saved.
    Byte(i8),
    /// A 16-bit whole number.
    Short(i16),
    /// A 32-bit whole number.
    Int(i32),
    /// A 64-bit whole number.
    Long(i64),
    /// A 32-bit float.
    Float(f32),
    /// A 64-bit float.
    Double(f64),
    /// A byte array.
    Bytes(Vec<u8>),
    /// A string. Modified UTF-8 is read as UTF-8.
    String(String),
    /// A list of tags of one kind.
    List(Vec<Tag>),
    /// Named tags, in the order of the file.
    Compound(Vec<(String, Tag)>),
    /// An int array.
    Ints(Vec<i32>),
    /// A long array.
    Longs(Vec<i64>),
}

impl Tag {
    /// The entry `name` of a compound.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Tag> {
        match self {
            Self::Compound(entries) => entries.iter().find(|(n, _)| n == name).map(|(_, t)| t),
            _ => None,
        }
    }

    /// A whole number of any width.
    #[must_use]
    pub fn int(&self) -> Option<i64> {
        match self {
            Self::Byte(v) => Some(i64::from(*v)),
            Self::Short(v) => Some(i64::from(*v)),
            Self::Int(v) => Some(i64::from(*v)),
            Self::Long(v) => Some(*v),
            _ => None,
        }
    }
}

/// Reads a compound in the network form: a compound tag with no name. Bytes after it are
/// not read.
///
/// # Errors
/// [`Error::Nbt`] when the data is no compound, ends early or nests over [`MAX_DEPTH`].
pub fn read_unnamed(bytes: &[u8]) -> Result<Tag, Error> {
    let mut r = Reader { bytes, at: 0 };
    if r.u8()? != 10 {
        return Err(Error::Nbt("the root is not a compound"));
    }
    r.payload(10, 0)
}

/// Reads the root tag of a file: a named compound. Its name is dropped.
///
/// # Errors
/// As [`read_unnamed`].
pub fn read(bytes: &[u8]) -> Result<Tag, Error> {
    let mut r = Reader { bytes, at: 0 };
    if r.u8()? != 10 {
        return Err(Error::Nbt("the root is not a compound"));
    }
    r.string()?;
    r.payload(10, 0)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], Error> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.bytes.len());
        let end = end.ok_or(Error::Nbt("the data ends inside a tag"))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.array::<1>()?[0])
    }

    fn i32(&mut self) -> Result<i32, Error> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    /// A length: an `i32` that must not be negative nor longer than the
    /// bytes left, so a forged length cannot make a huge allocation.
    fn len(&mut self, each: usize) -> Result<usize, Error> {
        let n = usize::try_from(self.i32()?).map_err(|_| Error::Nbt("a negative length"))?;
        if n.saturating_mul(each) > self.bytes.len() - self.at {
            return Err(Error::Nbt("a length past the end of the data"));
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String, Error> {
        let n = usize::from(u16::from_be_bytes(self.array()?));
        // ponytail: modified UTF-8 is read as UTF-8, lossily; block IDs are ASCII.
        // Upgrade path: decode CESU-8 pairs if a schematic needs them.
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Result<Tag, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Nbt("tags nested too deep"));
        }
        Ok(match kind {
            1 => Tag::Byte(i8::from_be_bytes(self.array()?)),
            2 => Tag::Short(i16::from_be_bytes(self.array()?)),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(i64::from_be_bytes(self.array()?)),
            5 => Tag::Float(f32::from_be_bytes(self.array()?)),
            6 => Tag::Double(f64::from_be_bytes(self.array()?)),
            7 => {
                let n = self.len(1)?;
                Tag::Bytes(self.take(n)?.to_vec())
            }
            8 => Tag::String(self.string()?),
            9 => self.list(depth)?,
            10 => self.compound(depth)?,
            11 => {
                let n = self.len(4)?;
                Tag::Ints((0..n).map(|_| self.i32()).collect::<Result<_, _>>()?)
            }
            12 => {
                let n = self.len(8)?;
                let longs = (0..n).map(|_| Ok(i64::from_be_bytes(self.array()?)));
                Tag::Longs(longs.collect::<Result<_, Error>>()?)
            }
            _ => return Err(Error::Nbt("an unknown tag type")),
        })
    }

    fn list(&mut self, depth: usize) -> Result<Tag, Error> {
        let kind = self.u8()?;
        let n = self.len(usize::from(kind != 0))?;
        if kind == 0 && n > 0 {
            return Err(Error::Nbt("a list of end tags"));
        }
        let items = (0..n).map(|_| self.payload(kind, depth + 1));
        Ok(Tag::List(items.collect::<Result<_, _>>()?))
    }

    fn compound(&mut self, depth: usize) -> Result<Tag, Error> {
        let mut entries = Vec::new();
        loop {
            let kind = self.u8()?;
            if kind == 0 {
                return Ok(Tag::Compound(entries));
            }
            let name = self.string()?;
            entries.push((name, self.payload(kind, depth + 1)?));
        }
    }
}
