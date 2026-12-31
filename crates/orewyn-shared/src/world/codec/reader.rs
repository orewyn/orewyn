//! A bounds-checked reader over bytes.

use crate::world::error::WorldError;
use crate::world::prelude::*;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }

    pub fn take(&mut self, n: usize) -> Result<&'a [u8], WorldError> {
        if self.bytes.len() < n {
            return Err(WorldError::Malformed("the bytes end early"));
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(head)
    }

    pub fn u8(&mut self) -> Result<u8, WorldError> {
        Ok(self.take(1)?[0])
    }

    pub fn u16(&mut self) -> Result<u16, WorldError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub fn u32(&mut self) -> Result<u32, WorldError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub fn i32(&mut self) -> Result<i32, WorldError> {
        Ok(i32::from_le_bytes(self.u32()?.to_le_bytes()))
    }

    /// A length that must fit in what is left, so a lying length cannot make a big allocation.
    pub fn count(&mut self, each: usize) -> Result<usize, WorldError> {
        let n = self.u32()? as usize;
        if n.checked_mul(each.max(1))
            .is_none_or(|t| t > self.bytes.len())
        {
            return Err(WorldError::Malformed("a count is longer than the bytes"));
        }
        Ok(n)
    }

    pub fn blob(&mut self) -> Result<&'a [u8], WorldError> {
        let n = self.count(1)?;
        self.take(n)
    }

    /// Every byte that is left.
    pub fn rest(&mut self) -> &'a [u8] {
        core::mem::take(&mut self.bytes)
    }

    pub fn finish(&self) -> Result<(), WorldError> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(WorldError::Malformed("bytes left over"))
        }
    }
}

pub(crate) fn put_count(out: &mut Vec<u8>, n: usize) {
    out.extend(u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes());
}

pub(crate) fn put_blob(out: &mut Vec<u8>, blob: &[u8]) {
    put_count(out, blob.len());
    out.extend_from_slice(blob);
}
