//! A chunk on the link: the bytes of `orewyn_shared::world::codec`. They hold
//! what a client is shown; the falling blocks and point of interest tickets of
//! a running world stay with the game instance.

use std::sync::Arc;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::codec::{decode_chunk, encode_chunk};
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// One chunk, owned by the message that was read.
struct Read(Arc<Chunk>);

/// One chunk to write.
struct Write<'a>(&'a Chunk);

impl Serialize for Write<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(&encode_chunk(self.0))
    }
}

impl<'de> Deserialize<'de> for Read {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Bytes;
        impl Visitor<'_> for Bytes {
            type Value = Read;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("the bytes of a chunk")
            }

            fn visit_bytes<E: serde::de::Error>(self, bytes: &[u8]) -> Result<Read, E> {
                decode_chunk(bytes)
                    .map(|c| Read(Arc::new(c)))
                    .map_err(E::custom)
            }
        }
        deserializer.deserialize_bytes(Bytes)
    }
}

/// `#[serde(with)]` for one chunk.
pub(super) mod one {
    use super::{Arc, Chunk, Deserialize, Deserializer, Read, Serialize, Serializer, Write};

    pub fn serialize<S: Serializer>(chunk: &Arc<Chunk>, s: S) -> Result<S::Ok, S::Error> {
        Write(chunk).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Chunk>, D::Error> {
        Read::deserialize(d).map(|r| r.0)
    }
}

/// `#[serde(with)]` for a list of chunks.
pub(super) mod many {
    use super::{Arc, Chunk, Deserializer, Read, SeqAccess, Serializer, Visitor, Write};
    use serde::ser::SerializeSeq as _;

    pub fn serialize<S: Serializer>(chunks: &[Arc<Chunk>], s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(chunks.len()))?;
        for chunk in chunks {
            seq.serialize_element(&Write(chunk))?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Arc<Chunk>>, D::Error> {
        struct List;
        impl<'de> Visitor<'de> for List {
            type Value = Vec<Arc<Chunk>>;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a list of chunks")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                // The count is the peer's: the list grows as chunks arrive.
                let mut out = Vec::new();
                while let Some(Read(chunk)) = seq.next_element()? {
                    out.push(chunk);
                }
                Ok(out)
            }
        }
        d.deserialize_seq(List)
    }
}
