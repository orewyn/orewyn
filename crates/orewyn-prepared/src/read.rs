//! Reading the file. Its bytes are outside bytes: nothing here panics, and nothing is
//! reserved for a length or a count that the file only claims.

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use orewyn_storage::file::check_size;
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

/// A file that fits its [`Identity`]. Only its header is in memory: a section is read from
/// the source when it is asked for.
#[derive(Debug)]
pub struct Prepared<S = File> {
    source: BufReader<S>,
    sections: Vec<Section>,
}

#[derive(Debug)]
struct Section {
    name: String,
    start: u64,
    length: u64,
    hash: [u8; 32],
}

impl<S: Read + Seek> Prepared<S> {
    /// The bytes of the section `name`, or `None` when the file has none.
    ///
    /// # Errors
    ///
    /// [`Refused::Altered`] when the bytes do not have the SHA-256 of the header, or they
    /// cannot be read.
    pub fn section(&mut self, name: &str) -> Result<Option<Vec<u8>>, Refused> {
        let Some(found) = self.sections.iter().find(|s| s.name == name) else {
            return Ok(None);
        };
        self.source.seek(SeekFrom::Start(found.start))?;
        // The source was as long as its header says, which is within the limit.
        let length = usize::try_from(found.length).map_err(io::Error::other)?;
        let mut bytes = Vec::with_capacity(length);
        let mut section = self.source.by_ref().take(found.length);
        section.read_to_end(&mut bytes)?;
        if Sha256::digest(&bytes).as_slice() != found.hash {
            return Err(Refused::Altered);
        }
        Ok(Some(bytes))
    }

    /// The names of the sections, in file order.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.sections.iter().map(|s| s.name.clone()).collect()
    }
}

/// Opens the file at `path`, which `identity` must have made.
///
/// # Errors
///
/// As [`parse`], or the file cannot be opened.
pub fn read(path: &Path, identity: &Identity<'_>) -> Result<Prepared, Refused> {
    parse(File::open(path)?, identity)
}

/// Reads the header of the file `source`, which `identity` must have made. The sections are
/// read and checked when they are asked for.
///
/// # Errors
///
/// The [`Refused`] that says why the file is not used.
pub fn parse<S: Read + Seek>(source: S, identity: &Identity<'_>) -> Result<Prepared<S>, Refused> {
    let mut source = BufReader::new(source);
    let size = source.seek(SeekFrom::End(0))?;
    check_size(size, MAX_FILE)?;
    source.rewind()?;
    if take(&mut source, MAGIC.len() as u64)? != MAGIC {
        return Err(Refused::Foreign);
    }
    for (want, refused) in [
        (identity.version, Refused::Version),
        (identity.extraction, Refused::Extraction),
        (identity.code, Refused::Code),
    ] {
        if text(&mut source)? != want.as_bytes() {
            return Err(refused);
        }
    }
    let count = u16::from_le_bytes(array(&mut source)?);
    if count > MAX_SECTIONS {
        return Err(Refused::Foreign);
    }
    let mut sections = Vec::new();
    for _ in 0..count {
        let name = text(&mut source)?;
        sections.push(Section {
            name: std::str::from_utf8(&name)?.to_owned(),
            start: 0,
            length: u64::from_le_bytes(array(&mut source)?),
            hash: array(&mut source)?,
        });
    }
    let mut end = source.stream_position()?;
    for section in &mut sections {
        section.start = end;
        end = end.checked_add(section.length).ok_or(Refused::Cut)?;
    }
    if end != size {
        return Err(Refused::Cut);
    }
    Ok(Prepared { source, sections })
}

/// The next bytes of `source`, at most `length` of them.
fn take(source: &mut impl Read, length: u64) -> io::Result<Vec<u8>> {
    let mut taken = Vec::new();
    source.take(length).read_to_end(&mut taken)?;
    Ok(taken)
}

fn array<const N: usize>(source: &mut impl Read) -> Result<[u8; N], Refused> {
    let mut taken = [0; N];
    match source.read_exact(&mut taken) {
        Ok(()) => Ok(taken),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Err(Refused::Cut),
        Err(e) => Err(e.into()),
    }
}

fn text(source: &mut impl Read) -> Result<Vec<u8>, Refused> {
    let length = u16::from_le_bytes(array(source)?);
    let text = take(source, length.into())?;
    if text.len() != usize::from(length) {
        return Err(Refused::Cut);
    }
    Ok(text)
}
