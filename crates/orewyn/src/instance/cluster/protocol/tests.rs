//! What the messages keep, and what is refused.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use serde::{Deserialize, Serialize};

use super::{CHUNKS_PER_MESSAGE, ToGame, ToProxy, command_messages, decode, encode};
use crate::model::{PlayerCommand, Text};

fn chunk(x: i32) -> Arc<Chunk> {
    let dimension = Dimension {
        min_y: -64,
        height: 384,
        sky_light: true,
    };
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    Arc::new(Chunk::empty(ChunkPos { x, z: 0 }, dimension, formats, 0, 0))
}

#[test]
fn a_command_comes_back_as_it_left() {
    for command in [
        PlayerCommand::Message(Text::plain("hi")),
        PlayerCommand::Chunks(vec![chunk(1), chunk(2)]),
        PlayerCommand::Forget(vec![(1, -1)]),
        PlayerCommand::ClearTitle,
        PlayerCommand::Vanished(true),
        PlayerCommand::Outline(
            5,
            Some(crate::model::Outline {
                name: "Ann".to_owned(),
                color: 12,
            }),
        ),
    ] {
        let sent = ToProxy::Command {
            session: 7,
            command,
        };
        assert_eq!(decode::<ToProxy>(&encode(&sent).unwrap()).unwrap(), sent);
    }
}

#[test]
fn a_whole_view_goes_in_several_messages() {
    let chunks: Vec<_> = (0..40).map(chunk).collect();
    let messages = command_messages(1, PlayerCommand::Chunks(chunks.clone()));
    let mut got = Vec::new();
    for message in messages {
        match message {
            ToProxy::Command {
                command: PlayerCommand::Chunks(part),
                ..
            } => {
                assert!(part.len() <= CHUNKS_PER_MESSAGE);
                got.extend(part);
            }
            other => assert!(matches!(other, ToProxy::Cookies(_)), "{other:?}"),
        }
    }
    assert_eq!(got, chunks);
}

/// The message of the version before and a later one with a new field.
#[test]
fn a_field_of_a_later_version_is_passed_over() {
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    enum Old {
        Left { session: u64 },
    }
    #[derive(Serialize, Deserialize)]
    enum New {
        Left {
            session: u64,
            #[serde(default)]
            why: String,
        },
    }
    let new = encode(&New::Left {
        session: 3,
        why: "moved".to_owned(),
    })
    .unwrap();
    assert_eq!(decode::<Old>(&new).unwrap(), Old::Left { session: 3 });
    let old = encode(&Old::Left { session: 4 }).unwrap();
    let New::Left { session, why } = decode(&old).unwrap();
    assert_eq!((session, why.as_str()), (4, ""));
}

#[test]
fn what_is_no_message_is_refused() {
    let mut long = encode(&ToGame::Left { session: 1 }).unwrap();
    long.push(0);
    for bytes in [long.as_slice(), &long[..3], &[], &[0xc1], &[0x91; 4096]] {
        assert!(decode::<ToGame>(bytes).is_err(), "{bytes:?}");
        assert!(decode::<ToProxy>(bytes).is_err(), "{bytes:?}");
    }
}

/// Chunk bytes are read inside a message, so hostile ones must not panic.
#[test]
fn altered_chunk_bytes_are_refused_or_read() {
    let message = encode(&ToProxy::Command {
        session: 1,
        command: PlayerCommand::Chunks(vec![chunk(0)]),
    })
    .unwrap();
    // Every byte of the names, the chunk header and the first sections.
    for at in 0..message.len().min(256) {
        for value in [0, 1, 0x7f, 0x80, 0xff] {
            let mut altered = message.clone();
            altered[at] = value;
            let _ = decode::<ToProxy>(&altered);
        }
    }
}

/// An instance that does not know `trace` yet reads the message all the same.
#[test]
fn an_older_instance_skips_the_trace_of_a_message() {
    #[derive(Deserialize)]
    enum Old {
        Left { session: u64 },
    }
    #[derive(Serialize)]
    enum New {
        Left { session: u64, trace: Option<String> },
    }
    let trace = Some("00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_owned());
    let bytes = encode(&New::Left { session: 4, trace }).unwrap();
    let Old::Left { session } = decode(&bytes).unwrap();
    assert_eq!(session, 4);
}

proptest::proptest! {
    #[test]
    fn any_bytes_are_a_message_or_refused(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..256),
        variant in "Joined|Login|Action|Left|Chunks|Status|Command",
    ) {
        // A map of one entry whose key names a kind of message, as a peer writes it.
        let length = u8::try_from(variant.len()).unwrap_or(0);
        let named = [&[0x81, 0xa0 | length][..], variant.as_bytes(), &bytes].concat();
        for input in [&bytes, &named] {
            let _ = decode::<ToGame>(input);
            let _ = decode::<ToProxy>(input);
        }
    }
}
