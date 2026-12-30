//! Reading the file. Its bytes are outside bytes: nothing here panics, and nothing is
//! reserved for a length or a count that the file only claims.

use std::io;
use std::ops::Range;
use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::{Identity, MAGIC, MAX_FILE, MAX_SECTIONS};

/// Why a file or a section of it is not used.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    /// The file cannot be read, or is over the size limit.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The file does not start as a prepared file does, or claims too many sections.
    #[error("it is not a prepared data file")]
    Foreign,
    /// The name of a section is not text.
    #[error("the name of a section of it is not text")]
    Name(#[from] std::str::Utf8Error),
    /// Another version of the game.
    #[error("it is of another version of the game")]
    Version,
    /// Another extraction of the game's data.
    #[error("it is of another extraction of the data")]
    Extraction,
    /// Another build of the code.
    #[error("it was made by other code")]
    Code,
    /// The file is shorter or longer than it says.
    #[error("it is cut or has bytes left over")]
    Cut,
    /// A section does not have its SHA-256.
    #[error("a section of it was altered")]
    Altered,
}

/// A file that fits its [`Identity`].
#[derive(Debug)]
pub struct Prepared {
    bytes: Vec<u8>,
    sections: Vec<Section>,
}

#[derive(Debug)]
struct Section {
    name: String,
    at: Range<usize>,
    hash: [u8; 32],
}

impl Prepared {
    /// The bytes of the section `name`, or `None` when the file has none.
    ///
    /// # Errors
    ///
    /// [`Refused::Altered`] when the bytes do not have the SHA-256 of the header.
    pub fn section(&self, name: &str) -> Result<Option<&[u8]>, Refused> {
        let Some(found) = self.sections.iter().find(|s| s.name == name) else {
            return Ok(None);
        };
        let bytes = self.bytes.get(found.at.clone()).ok_or(Refused::Cut)?;
        if Sha256::digest(bytes).as_slice() != found.hash {
            return Err(Refused::Altered);
        }
        Ok(Some(bytes))
    }

    /// The names of the sections, in file order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.sections.iter().map(|s| s.name.as_str())
    }
}

/// Reads the file at `path`, which `identity` must have made.
///
/// # Errors
///
/// As [`parse`], or the file cannot be read or is over the size limit.
pub fn read(path: &Path, identity: &Identity<'_>) -> Result<Prepared, Refused> {
    parse(orewyn_storage::read_within(path, MAX_FILE)?, identity)
}

/// Reads the header of the file `bytes`, which `identity` must have made. The sections are
/// checked when they are asked for.
///
/// # Errors
///
/// The [`Refused`] that says why the file is not used.
pub fn parse(bytes: Vec<u8>, identity: &Identity<'_>) -> Result<Prepared, Refused> {
    let mut rest = bytes.as_slice();
    if take(&mut rest, MAGIC.len()).ok() != Some(MAGIC.as_slice()) {
        return Err(Refused::Foreign);
    }
    for (want, refused) in [
        (identity.version, Refused::Version),
        (identity.extraction, Refused::Extraction),
        (identity.code, Refused::Code),
    ] {
        if text(&mut rest)? != want.as_bytes() {
            return Err(refused);
        }
    }
    let count = u16::from_le_bytes(array(&mut rest)?);
    if count > MAX_SECTIONS {
        return Err(Refused::Foreign);
    }
    let mut claimed = Vec::new();
    for _ in 0..count {
        let name = std::str::from_utf8(text(&mut rest)?)?;
        let length = u64::from_le_bytes(array(&mut rest)?);
        claimed.push((name.to_owned(), length, array::<32>(&mut rest)?));
    }
    let mut start = bytes.len() - rest.len();
    let mut sections = Vec::with_capacity(claimed.len());
    for (name, length, hash) in claimed {
        let end = usize::try_from(length)
            .ok()
            .and_then(|length| start.checked_add(length))
            .ok_or(Refused::Cut)?;
        let at = start..end;
        sections.push(Section { name, at, hash });
        start = end;
    }
    if start != bytes.len() {
        return Err(Refused::Cut);
    }
    Ok(Prepared { bytes, sections })
}

fn take<'a>(rest: &mut &'a [u8], length: usize) -> Result<&'a [u8], Refused> {
    let (taken, left) = rest.split_at_checked(length).ok_or(Refused::Cut)?;
    *rest = left;
    Ok(taken)
}

fn array<const N: usize>(rest: &mut &[u8]) -> Result<[u8; N], Refused> {
    let (taken, left) = rest.split_first_chunk::<N>().ok_or(Refused::Cut)?;
    *rest = left;
    Ok(*taken)
}

fn text<'a>(rest: &mut &'a [u8]) -> Result<&'a [u8], Refused> {
    let length = u16::from_le_bytes(array(rest)?);
    take(rest, usize::from(length))
}
