//! The replay file: the magic `OREWRPL2`, then records, each a little-endian
//! `u32` length and that many bytes of JSON. The first record is the
//! [`Header`], every other one a [`TickRecord`].

use std::collections::BTreeMap;
use std::io::{self, Write};

use crate::model::Input;
use serde::{Deserialize, Serialize};

/// The first eight bytes of a replay file.
pub const MAGIC: &[u8; 8] = b"OREWRPL2";

/// The largest record the reader accepts.
const MAX_RECORD: usize = 256 * 1024 * 1024;

/// What a run needs to be the same as the recorded one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Header {
    /// The orewyn version that recorded.
    pub orewyn: String,
    /// The protocol version of the edge.
    pub protocol: i32,
    /// Milliseconds between ticks when it recorded.
    pub tick_ms: u64,
    /// A digest of each part of the config that a tick's output depends on.
    pub config: BTreeMap<String, u64>,
    /// A digest of each plugin package, by file name.
    pub packages: BTreeMap<String, u64>,
    /// Whether the records keep the outputs, not only their digest.
    pub full: bool,
    /// The seed of each world that loads chunks: a world with none in the config gets a
    /// random one, which a replay takes from here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seeds: BTreeMap<String, i64>,
}

/// The generation and lighting steps of one world and tick, by the position of their chunks.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct ChunkJobs {
    /// The steps that the tick handed out, in order. They read the chunks as they were then.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handed_out: Vec<(i32, i32)>,
    /// The finished steps whose results the tick applied.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taken_in: Vec<(i32, i32)>,
}

impl ChunkJobs {
    /// Whether the tick did neither.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.handed_out.is_empty() && self.taken_in.is_empty()
    }
}

/// One tick: what it drained and what it answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TickRecord {
    /// The tick number, from 1.
    pub tick: u64,
    /// The inputs that the tick took from the edge, in the order it took them.
    pub inputs: Vec<Input>,
    /// The reload sets that the tick applied before it ran, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reload: Vec<ReloadRecord>,
    /// The chunk steps that the tick handed out and took in, in each world. When a step is
    /// done depends on the clock, so a replay takes that from here
    /// ([ADR i1505](../../../../../docs/adr/i1505-chunks-are-made-beside-the-ticks.md)).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub jobs: BTreeMap<String, ChunkJobs>,
    /// The average tick time that plugins could read in this tick, in microseconds.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tick_micros: u32,
    /// A stable hash of the tick's outputs.
    pub digest: u64,
    /// The outputs as text, when the header says `full`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outputs: Option<Vec<String>>,
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
const fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A file of a reload set: a package that was added or changed, or removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReloadFile {
    /// The file name in the plugin directory.
    pub name: String,
    /// The package bytes, as hex; `None` for a package that was removed.
    #[serde(with = "hex_bytes")]
    pub bytes: Option<Vec<u8>>,
}

/// A reload set as the tick that applied it saw it
/// ([ADR 0084](../../../../docs/adr/0084-reload-in-replay.md)).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ReloadRecord {
    /// The packages of the set.
    pub files: Vec<ReloadFile>,
    /// The text of the config file, when it is part of the set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
}

mod hex_bytes {
    use std::fmt::Write;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[allow(clippy::ref_option, reason = "serde's `with` passes a reference")]
    pub fn serialize<S: Serializer>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref()
            .map(|b| {
                b.iter().fold(String::new(), |mut out, x| {
                    let _ = write!(out, "{x:02x}");
                    out
                })
            })
            .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        let Some(text) = Option::<String>::deserialize(d)? else {
            return Ok(None);
        };
        (0..text.len())
            .step_by(2)
            .map(|i| {
                text.get(i..i + 2)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                    .ok_or_else(|| serde::de::Error::custom("not hex"))
            })
            .collect::<Result<Vec<u8>, _>>()
            .map(Some)
    }
}

/// A whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayFile {
    /// The header.
    pub header: Header,
    /// The ticks, in order.
    pub ticks: Vec<TickRecord>,
}

/// Why a file cannot be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ReplayError {
    /// The file does not start with the magic.
    #[error("not an orewyn replay file (wrong magic)")]
    Magic,
    /// The file ends inside a record.
    #[error("the replay file is truncated after {ticks} ticks")]
    Truncated {
        /// The ticks that were complete.
        ticks: usize,
    },
    /// A record is not valid.
    #[error("bad replay record {index}: {reason}")]
    Record {
        /// The record, 0 for the header.
        index: usize,
        /// Why.
        reason: String,
    },
    /// Writing or reading failed.
    #[error("replay file I/O: {0}")]
    Io(#[from] io::Error),
}

/// Writes the magic and the header.
///
/// # Errors
///
/// A failed write.
pub fn write_header(out: &mut impl Write, header: &Header) -> Result<(), ReplayError> {
    out.write_all(MAGIC)?;
    write_record(out, header)
}

/// Writes one record.
pub(crate) fn write_record(
    out: &mut impl Write,
    record: &impl Serialize,
) -> Result<(), ReplayError> {
    let bytes = serde_json::to_vec(record).map_err(|e| ReplayError::Record {
        index: 0,
        reason: e.to_string(),
    })?;
    let len = u32::try_from(bytes.len()).map_err(|_| ReplayError::Record {
        index: 0,
        reason: "record over 4 GiB".to_owned(),
    })?;
    // One write, so that a sink that is read while it is written holds whole records.
    let mut framed = Vec::with_capacity(bytes.len() + 4);
    framed.extend_from_slice(&len.to_le_bytes());
    framed.extend_from_slice(&bytes);
    out.write_all(&framed)?;
    Ok(())
}

/// Reads a whole file. It never panics: bad input is an error.
///
/// # Errors
///
/// A file with another magic, a truncated file or a record that does not parse.
pub fn read(bytes: &[u8]) -> Result<ReplayFile, ReplayError> {
    let body = bytes.strip_prefix(MAGIC).ok_or(ReplayError::Magic)?;
    let mut records = Records { rest: body };
    let header: Header = match records.next_record::<Header>(0, 0)? {
        Some(h) => h,
        None => return Err(ReplayError::Truncated { ticks: 0 }),
    };
    let mut ticks: Vec<TickRecord> = Vec::new();
    while let Some(t) = records.next_record::<TickRecord>(ticks.len() + 1, ticks.len())? {
        ticks.push(t);
    }
    Ok(ReplayFile { header, ticks })
}

pub(super) struct Records<'a> {
    pub(super) rest: &'a [u8],
}

impl Records<'_> {
    pub(super) fn next_record<T: for<'de> Deserialize<'de>>(
        &mut self,
        index: usize,
        ticks: usize,
    ) -> Result<Option<T>, ReplayError> {
        if self.rest.is_empty() {
            return Ok(None);
        }
        let truncated = || ReplayError::Truncated { ticks };
        let (len, tail) = self.rest.split_at_checked(4).ok_or_else(truncated)?;
        let len = len
            .try_into()
            .map(u32::from_le_bytes)
            .map_err(|_| truncated())?;
        let len = usize::try_from(len).map_err(|_| truncated())?;
        if len > MAX_RECORD {
            return Err(ReplayError::Record {
                index,
                reason: format!("record of {len} bytes is over the limit"),
            });
        }
        let (body, tail) = tail.split_at_checked(len).ok_or_else(truncated)?;
        self.rest = tail;
        serde_json::from_slice(body)
            .map(Some)
            .map_err(|e| ReplayError::Record {
                index,
                reason: e.to_string(),
            })
    }
}
