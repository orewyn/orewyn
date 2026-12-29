//! Reading a [`Tag`] from bytes that are not trusted. Nesting uses an explicit stack, so a deep
//! value takes a few hundred bytes of the plugin's stack, not one frame for each level.

use alloc::string::String;
use alloc::vec::Vec;

use super::{Compound, Error, Tag};
use crate::{MAX_DEPTH, decode_string, reserve_for, tag, take, take_array};

/// The error of a tag that the data cuts off.
const ENDS: Error = Error::Nbt("the data ends inside a tag");

/// The error of a root that is no compound.
const NO_ROOT: Error = Error::Nbt("the root is not a compound");

/// Reads a compound in the network form, a compound tag with no name, which must be all of
/// `bytes`.
///
/// # Errors
/// [`Error::Nbt`] when the data is no compound, ends early, goes on after it, nests over
/// [`MAX_DEPTH`] or holds a string that is not valid.
pub fn read_unnamed(bytes: &[u8]) -> Result<Compound, Error> {
    let mut r = Reader(bytes);
    if r.u8()? != tag::COMPOUND {
        return Err(NO_ROOT);
    }
    let root = r.compound_root()?;
    if r.0.is_empty() {
        Ok(root)
    } else {
        Err(Error::Nbt("bytes after the value"))
    }
}

/// Reads the root tag of a file: a named compound. Its name is dropped, and bytes after it are
/// not read.
///
/// # Errors
/// As [`read_unnamed`].
pub fn read(bytes: &[u8]) -> Result<Compound, Error> {
    let mut r = Reader(bytes);
    if r.u8()? != tag::COMPOUND {
        return Err(NO_ROOT);
    }
    r.string()?;
    r.compound_root()
}

/// A list or compound that is being read.
enum Open {
    List {
        element: u8,
        left: usize,
        items: Vec<Tag>,
    },
    Compound {
        entries: Compound,
        /// The name of the value that is being read.
        name: String,
    },
}

impl Open {
    fn compound() -> Self {
        Self::Compound {
            entries: Compound::new(),
            name: String::new(),
        }
    }

    /// Adds a finished child. A list takes a value out of its wrapper, as vanilla does.
    fn push(&mut self, value: Tag) {
        match self {
            Self::List { items, .. } => items.push(unwrapped(value)),
            Self::Compound { entries, name } => {
                entries.insert(core::mem::take(name), value);
            }
        }
    }

    fn close(self) -> Tag {
        match self {
            Self::List { items, .. } => Tag::List(items),
            Self::Compound { entries, .. } => Tag::Compound(entries),
        }
    }
}

/// What an item of a list stands for, as in vanilla. It is the value of a compound that holds
/// one value under an empty name, or the item itself.
#[must_use]
pub fn unwrapped(value: Tag) -> Tag {
    match value {
        Tag::Compound(mut c) if c.len() == 1 && c.contains_key("") => {
            c.remove("").unwrap_or(Tag::Compound(c))
        }
        other => other,
    }
}

/// The result of starting to read one value.
enum Next {
    Done(Tag),
    Opened(Open),
}

/// What is left to read.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Error> {
        take(&mut self.0, n).map_err(|_| ENDS)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        take_array(&mut self.0).map_err(|_| ENDS)
    }

    fn u8(&mut self) -> Result<u8, Error> {
        Ok(self.array::<1>()?[0])
    }

    /// A length of items of `each` bytes or more. It is not negative nor longer than the
    /// bytes left. Thus a forged length cannot make a huge allocation.
    fn len(&mut self, each: usize) -> Result<usize, Error> {
        let n = i32::from_be_bytes(self.array()?);
        let n = usize::try_from(n).map_err(|_| Error::Nbt("a negative length"))?;
        if n.saturating_mul(each) > self.0.len() {
            return Err(Error::Nbt("a length past the end of the data"));
        }
        Ok(n)
    }

    fn string(&mut self) -> Result<String, Error> {
        let n = u16::from_be_bytes(self.array()?);
        let bytes = self.take(n.into())?;
        decode_string(bytes, false).ok_or(Error::Nbt("a string that is not valid"))
    }

    /// The entries of the root compound, whose type and name are read.
    fn compound_root(&mut self) -> Result<Compound, Error> {
        match self.value(Next::Opened(Open::compound()))? {
            Tag::Compound(root) => Ok(root),
            _ => Err(NO_ROOT),
        }
    }

    /// Reads the rest of the value that `next` started. The root counts as a level.
    fn value(&mut self, mut next: Next) -> Result<Tag, Error> {
        let mut stack: Vec<Open> = Vec::new();
        loop {
            match next {
                Next::Opened(_) if stack.len() >= MAX_DEPTH => {
                    return Err(Error::Nbt("tags nested too deep"));
                }
                Next::Opened(open) => stack.push(open),
                Next::Done(value) => match stack.last_mut() {
                    Some(parent) => parent.push(value),
                    None => return Ok(value),
                },
            }
            next = self.child(&mut stack)?;
        }
    }

    /// Starts the next child of the innermost open tag, or closes it.
    fn child(&mut self, stack: &mut Vec<Open>) -> Result<Next, Error> {
        match stack.last_mut() {
            Some(Open::List { element, left, .. }) if *left > 0 => {
                *left -= 1;
                return self.start(*element);
            }
            Some(Open::Compound { name, .. }) => {
                let kind = self.u8()?;
                if kind != tag::END {
                    *name = self.string()?;
                    return self.start(kind);
                }
            }
            _ => {}
        }
        // `value` pushed or kept an open tag before each call.
        stack.pop().map(|open| Next::Done(open.close())).ok_or(ENDS)
    }

    fn start(&mut self, kind: u8) -> Result<Next, Error> {
        let value = match kind {
            tag::BYTE => Tag::Byte(i8::from_be_bytes(self.array()?)),
            tag::SHORT => Tag::Short(i16::from_be_bytes(self.array()?)),
            tag::INT => Tag::Int(i32::from_be_bytes(self.array()?)),
            tag::LONG => Tag::Long(i64::from_be_bytes(self.array()?)),
            tag::FLOAT => Tag::Float(f32::from_be_bytes(self.array()?)),
            tag::DOUBLE => Tag::Double(f64::from_be_bytes(self.array()?)),
            tag::BYTE_ARRAY => {
                let n = self.len(1)?;
                Tag::from_unsigned(self.take(n)?)
            }
            tag::STRING => Tag::String(self.string()?),
            tag::LIST => return Ok(Next::Opened(self.list()?)),
            tag::COMPOUND => return Ok(Next::Opened(Open::compound())),
            tag::INT_ARRAY => Tag::IntArray(self.numbers(i32::from_be_bytes)?),
            tag::LONG_ARRAY => Tag::LongArray(self.numbers(i64::from_be_bytes)?),
            _ => return Err(Error::Nbt("an unknown tag type")),
        };
        Ok(Next::Done(value))
    }

    fn list(&mut self) -> Result<Open, Error> {
        let element = self.u8()?;
        // A list of end tags holds nothing.
        let left = self.len(usize::from(element != tag::END))?;
        if element == tag::END && left > 0 {
            return Err(Error::Nbt("a list of end tags"));
        }
        let items = Vec::with_capacity(reserve_for(left, self.0.len()));
        Ok(Open::List {
            element,
            left,
            items,
        })
    }

    fn numbers<T, const N: usize>(&mut self, of: fn([u8; N]) -> T) -> Result<Vec<T>, Error> {
        let n = self.len(N)?;
        (0..n).map(|_| Ok(of(self.array()?))).collect()
    }
}
