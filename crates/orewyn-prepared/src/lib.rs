//! The container of `prepared.bin`, which keeps tables that were made from other files: a
//! header that says what made them, and sections that are each checked alone
//! ([ADR-2971](../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).
//! It knows no table: a section is a name and bytes.
//!
//! The file is the magic number, the three texts of [`Identity`], the number of sections, for
//! each section its name, length and SHA-256, and then the sections in that order. A text
//! follows its length in two bytes; numbers are little endian.
#![forbid(unsafe_code)]
#![deny(missing_docs, clippy::indexing_slicing, clippy::string_slice)]

mod read;
mod write;

pub use read::{Prepared, Refused, parse, read};
pub use write::write;

/// The first bytes of the file.
const MAGIC: &[u8; 8] = b"ORWNPREP";
/// The most bytes of a file that is read or written.
const MAX_FILE: u64 = 128 << 20;
/// The most sections of a file.
const MAX_SECTIONS: u16 = 64;

/// What made the tables of a file. A file of which any part differs is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity<'a> {
    /// The version of the game whose files the tables are from.
    pub version: &'a str,
    /// The extraction that wrote those files.
    pub extraction: &'a str,
    /// The hash of the code that defines and builds the tables.
    pub code: &'a str,
}
