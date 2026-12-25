//! A small reader and writer for uncompressed binary NBT (big-endian, Java edition).

use alloc::string::String;
use alloc::vec::Vec;

use super::Error;

/// The deepest nesting of compounds and lists read.
const MAX_DEPTH: usize = 32;

/// One NBT value.
#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    Bytes(Vec<u8>),
    String(String),
    List(Vec<Tag>),
    Compound(Vec<(String, Tag)>),
    Ints(Vec<i32>),
    Longs(Vec<i64>),
}

impl Tag {
    /// The entry `name` of a compound.
    pub fn get(&self, name: &str) -> Option<&Tag> {
        match self {
            Self::Compound(entries) => entries.iter().find(|(n, _)| n == name).map(|(_, t)| t),
            _ => None,
        }
    }

    /// A whole number of any width.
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

/// Reads a compound in the network form: a compound tag with no name.
pub fn read_unnamed(bytes: &[u8]) -> Result<Tag, Error> {
    let mut r = Reader { bytes, at: 0 };
    if r.u8()? != 10 {
        return Err(Error::Nbt("the root is not a compound"));
    }
    r.payload(10, 0)
}

/// Reads the root tag: a named compound.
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

/// Writes `root` as the root of a file: a compound with an empty name.
pub fn write(root: &Tag, out: &mut Vec<u8>) {
    out.extend([kind(root), 0, 0]);
    write_payload(root, out);
}

fn kind(tag: &Tag) -> u8 {
    match tag {
        Tag::Byte(_) => 1,
        Tag::Short(_) => 2,
        Tag::Int(_) => 3,
        Tag::Long(_) => 4,
        Tag::Float(_) => 5,
        Tag::Double(_) => 6,
        Tag::Bytes(_) => 7,
        Tag::String(_) => 8,
        Tag::List(_) => 9,
        Tag::Compound(_) => 10,
        Tag::Ints(_) => 11,
        Tag::Longs(_) => 12,
    }
}

/// A length. What is written was built in memory, far below `i32::MAX` items.
fn length(n: usize, out: &mut Vec<u8>) {
    out.extend(i32::try_from(n).unwrap_or(i32::MAX).to_be_bytes());
}

/// A name or string; NBT cannot hold more than 65535 bytes, so the rest is cut.
fn string(s: &str, out: &mut Vec<u8>) {
    let n = u16::try_from(s.len()).unwrap_or(u16::MAX);
    out.extend(n.to_be_bytes());
    out.extend(&s.as_bytes()[..usize::from(n)]);
}

/// Writes a tag without its type and name.
pub fn write_payload(tag: &Tag, out: &mut Vec<u8>) {
    match tag {
        Tag::Byte(v) => out.extend(v.to_be_bytes()),
        Tag::Short(v) => out.extend(v.to_be_bytes()),
        Tag::Int(v) => out.extend(v.to_be_bytes()),
        Tag::Long(v) => out.extend(v.to_be_bytes()),
        Tag::Float(v) => out.extend(v.to_be_bytes()),
        Tag::Double(v) => out.extend(v.to_be_bytes()),
        Tag::Bytes(v) => {
            length(v.len(), out);
            out.extend(v);
        }
        Tag::String(v) => string(v, out),
        Tag::List(items) => {
            out.push(items.first().map_or(0, kind));
            length(items.len(), out);
            for i in items {
                write_payload(i, out);
            }
        }
        Tag::Compound(entries) => {
            for (name, value) in entries {
                out.push(kind(value));
                string(name, out);
                write_payload(value, out);
            }
            out.push(0);
        }
        Tag::Ints(v) => {
            length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
        Tag::Longs(v) => {
            length(v.len(), out);
            for i in v {
                out.extend(i.to_be_bytes());
            }
        }
    }
}
