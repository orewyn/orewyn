//! `host:display`: a plugin plays and stops sounds, from a place, a player
//! and an NPC, and is refused over the limits.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::tools::testclient::Seen;

fn stopped(name: Option<&str>, category: Option<&str>) -> Seen {
    Seen::SoundStopped {
        name: name.map(str::to_owned),
        category: category.map(str::to_owned),
    }
}

#[tokio::test]
async fn a_plugin_plays_and_stops_sounds_and_is_refused_over_the_limits() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:sounds", scope), TWO_WORLDS).await;
        let (mut ann, joined) = join(&instance, "Ann").await;
        let seen = seen(&mut ann, 2000).await;
        let (first, later) = seen.split_at(7.min(seen.len()));
        assert_eq!(
            first,
            [
                Seen::PlayedSound {
                    name: "minecraft:block.note_block.pling".into(),
                    category: "Record".into(),
                    at: (1.5, 65.0, 2.5),
                    volume: 2.0,
                    pitch: 0.5,
                    seed: 7,
                },
                Seen::EntitySound {
                    name: "mypack:jingle/win".into(),
                    category: "Ui".into(),
                    entity: joined.entity_id,
                    volume: 1.0,
                    pitch: 1.0,
                    seed: 0,
                },
                stopped(Some("mypack:jingle/win"), None),
                stopped(None, Some("Music")),
                message("refused: a sound name has at most 256 bytes, not 257"),
                message("refused: `No Such Sound` is not a sound name"),
                message("refused: a volume is at most 1000000, not 1001000"),
            ],
            "at scope {scope:?}"
        );
        // The NPC that does not exist plays nothing.
        let [Seen::EntitySound { name, entity, .. }, stops @ .., refused] = later else {
            panic!("at scope {scope:?}: {later:?}");
        };
        assert_eq!(name, "minecraft:entity.villager.yes");
        assert_ne!(*entity, joined.entity_id);
        assert_eq!(stops, vec![stopped(None, None); 30], "at scope {scope:?}");
        assert_eq!(
            *refused,
            message("32: at most 32 sounds a tick for one player")
        );
        instance.shutdown().await;
    }
}
