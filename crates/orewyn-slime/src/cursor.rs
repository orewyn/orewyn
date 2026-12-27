//! A bounded reader over the big-endian fields of a Slime file.

use orewyn_model::wire::NbtCompound;

/// What is left of the input.
pub(super) struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    pub const fn new(bytes: &'a [u8]) -> Self {
        Self(bytes)
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (head, tail) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| format!("the file ends {} bytes early", n - self.0.len()))?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8, String> {
        Ok(u8::from_be_bytes(self.array()?))
    }

    pub fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> Result<i32, String> {
        Ok(i32::from_be_bytes(self.array()?))
    }

    /// An `int` that is a size or a count, at most `max`.
    pub fn size(&mut self, max: usize, what: &str) -> Result<usize, String> {
        let n = self.i32()?;
        usize::try_from(n)
            .ok()
            .filter(|n| *n <= max)
            .ok_or_else(|| format!("{what} is {n}, outside 0 to {max}"))
    }

    /// An `int` size and that many bytes.
    pub fn blob(&mut self, what: &str) -> Result<&'a [u8], String> {
        let n = self.size(self.0.len(), what)?;
        self.take(n)
    }

    /// An `int` size and a compound of that many bytes; `None` for a size of 0.
    pub fn compound(&mut self, what: &str) -> Result<Option<NbtCompound>, String> {
        let bytes = self.blob(what)?;
        if bytes.is_empty() {
            return Ok(None);
        }
        parse(bytes, what).map(Some)
    }

    /// `int` compressed size, `int` size and the zstd data.
    pub fn zstd(&mut self, what: &str) -> Result<Vec<u8>, String> {
        self.zstd_within(super::MAX_PART, what)
    }

    /// [`Self::zstd`] for data that expands to at most `max` bytes.
    pub fn zstd_within(&mut self, max: usize, what: &str) -> Result<Vec<u8>, String> {
        let packed = self.size(self.0.len(), what)?;
        let size = self.size(max, what)?;
        let out = orewyn_storage::zstd::decompress(self.take(packed)?, size)
            .map_err(|e| format!("{what}: {e}"))?;
        if out.len() != size {
            return Err(format!("{what} has {} bytes, not {size}", out.len()));
        }
        Ok(out)
    }

    pub fn finish(&self) -> Result<(), String> {
        match self.0.len() {
            0 => Ok(()),
            n => Err(format!("{n} bytes follow the end")),
        }
    }
}

/// A named-root compound that fills `bytes`.
pub(super) fn parse(bytes: &[u8], what: &str) -> Result<NbtCompound, String> {
    let mut input = bytes;
    let (_, c) = NbtCompound::decode_named(&mut input).map_err(|e| format!("{what}: {e}"))?;
    if input.is_empty() {
        Ok(c)
    } else {
        Err(format!("{what} has bytes after its compound"))
    }
}
