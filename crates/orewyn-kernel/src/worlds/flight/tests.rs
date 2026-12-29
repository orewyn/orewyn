use std::sync::{Arc, Barrier};

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use uuid::Uuid;

use crate::kernel::handles::SharedHandles;
use crate::kernel::worlds::{Catalog, DataOwner, NewWorld, Op, Sender, WorldLimits, Worlds};
use crate::model::statistics::Statistics;
use crate::model::{PlayerStore, SavedPlayer};
use orewyn_contracts::contracts::Handle;

const BY: Sender<'static> = Sender::outside_a_call("a:b");
const PLAYER: Uuid = Uuid::from_u128(1);
const MOB: Uuid = Uuid::from_u128(2);
const AT: DataOwner = DataOwner::chunk(0, 0);

struct NoPlayers;

impl PlayerStore for NoPlayers {
    fn load(&self, _: Uuid) -> Result<Option<SavedPlayer>, String> {
        Ok(None)
    }
    fn statistics(&self, _: Uuid) -> Statistics {
        Statistics::default()
    }
    fn save(&self, _: Uuid, _: &SavedPlayer) -> Result<(), String> {
        Ok(())
    }
    fn plugin_data(&self, _: Uuid) -> Result<Option<Vec<u8>>, String> {
        Ok(Some(Vec::new()))
    }
    fn set_plugin_data(&self, _: Uuid, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

fn worlds() -> (Worlds, Handle) {
    let limits = WorldLimits {
        max_worlds: 4,
        entities: 4,
    };
    let worlds = Worlds::new(SharedHandles::new(), "w".to_owned(), limits);
    worlds.add_world("w", (0.0, 0.0, 0.0), [0.0; 2], true);
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let at = ChunkPos { x: 0, z: 0 };
    let chunk = Chunk::empty(at, Dimension::OVERWORLD, formats, 0, 0);
    worlds.publish_chunks("w", [Arc::new(chunk)], &[]);
    worlds.set_player_store(Some(Arc::new(NoPlayers)));
    worlds.update_named_entities(|held| {
        held.insert(("w".to_owned(), MOB), Arc::from([]));
    });
    worlds.set_catalog(Catalog {
        max_saved: 4,
        ..Catalog::default()
    });
    let handle = worlds.handles().ensure_world("w");
    worlds.publish_view();
    (worlds, handle)
}

fn entry(value: i32) -> Vec<u8> {
    nbt::write_unnamed(&Compound::from([("v".into(), Tag::Int(value))]))
}

fn shared(value: i32) -> Vec<u8> {
    let fields = [("v".into(), Tag::Int(value)), ("s".into(), Tag::Byte(1))];
    nbt::write_unnamed(&Compound::from(fields))
}

fn value(held: &[u8], key: &str) -> Option<i32> {
    if held.is_empty() {
        return None;
    }
    let held = nbt::read_unnamed(held).unwrap();
    match held.get(key) {
        Some(Tag::Compound(e)) => match e.get("v") {
            Some(Tag::Int(v)) => Some(*v),
            _ => None,
        },
        _ => None,
    }
}

/// What a plugin reads of its value on the world, the chunk, the player and the entity.
fn read(view: &Worlds, world: Handle) -> [Option<i32>; 4] {
    [
        view.world_data(world),
        view.plugin_data(world, AT),
        view.player_plugin_data(PLAYER),
        view.named_entity_data(world, MOB),
    ]
    .map(|held| value(&held.unwrap(), "a:b/k"))
}

fn write(view: &Worlds, world: Handle, v: i32) {
    let e = entry(v);
    view.set_world_data(&BY, world, "a:b/k", &e).unwrap();
    view.set_plugin_data(&BY, world, AT, "a:b/k", &e).unwrap();
    view.set_player_plugin_data(&BY, PLAYER, "a:b/k", &e)
        .unwrap();
    view.set_named_entity_data(&BY, world, MOB, "a:b/k", &e)
        .unwrap();
}

fn new_world() -> NewWorld {
    NewWorld {
        id: "a:new".to_owned(),
        spawn: None,
        generator: None,
        seed: None,
    }
}

#[test]
fn a_plugin_beside_the_kernel_reads_what_is_taken_and_not_published() {
    let (worlds, world) = worlds();
    let view = worlds.latest_view();
    write(&view, world, 1);
    view.create_saved(&BY, new_world()).unwrap();
    assert_eq!(read(&view, world), [None; 4], "not taken yet");
    let barrier = Barrier::new(2);
    std::thread::scope(|s| {
        s.spawn(|| {
            barrier.wait();
            assert_eq!(read(&view, world), [Some(1); 4]);
            let again = view.create_saved(&BY, new_world());
            assert_eq!(again, Err("world `a:new` exists".to_owned()));
        });
        let taken = worlds.take();
        assert_eq!(taken.len(), 5);
        barrier.wait();
    });
}

#[test]
fn a_view_of_before_the_publication_keeps_what_it_showed() {
    let (worlds, world) = worlds();
    write(&worlds, world, 1);
    let _ = worlds.take();
    let old = worlds.latest_view();
    assert_eq!(read(&old, world), [Some(1); 4]);
    // The test applies nothing, so the next view shows the values of no write.
    worlds.seal_writes();
    worlds.publish_applied();
    assert_eq!(read(&worlds.latest_view(), world), [None; 4]);
    // Players are read from their store, which the test never writes.
    assert_eq!(read(&old, world), [Some(1), Some(1), None, Some(1)]);
}

#[test]
fn an_older_view_never_reads_a_players_value_that_is_gone() {
    let (worlds, world) = worlds();
    write(&worlds, world, 1);
    let _ = worlds.take();
    let old = worlds.latest_view();
    worlds.seal_writes();
    worlds.publish_applied();
    write(&worlds, world, 2);
    let _ = worlds.take();
    // Players are read live, so their value goes with what is taken now.
    assert_eq!(read(&old, world), [Some(1), Some(1), Some(2), Some(1)]);
}

#[test]
fn a_create_that_is_dropped_keeps_the_handle_of_a_world_that_is_there() {
    let (worlds, world) = worlds();
    worlds.drop_pending("w");
    assert!(worlds.world_data(world).is_ok());
}

#[test]
fn what_is_taken_after_the_seal_outlives_the_publication() {
    let (worlds, world) = worlds();
    write(&worlds, world, 1);
    let _ = worlds.take();
    worlds.seal_writes();
    write(&worlds, world, 2);
    let _ = worlds.take_ops();
    worlds.publish_applied();
    assert_eq!(read(&worlds.latest_view(), world), [Some(2); 4]);
    worlds.seal_writes();
    worlds.publish_applied();
    assert_eq!(read(&worlds.latest_view(), world), [None; 4]);
}

#[test]
fn a_write_is_checked_against_what_is_taken_before_it() {
    let (worlds, world) = worlds();
    let other = Sender::outside_a_call("c:d");
    worlds
        .set_world_data(&BY, world, "a:b/k", &shared(1))
        .unwrap();
    let _ = worlds.take_ops();
    // Another plugin may change the key only because the taken write shares it.
    worlds
        .set_world_data(&other, world, "a:b/k", &shared(2))
        .unwrap();
    let _ = worlds.take_ops();
    let held = worlds.world_data(world).unwrap();
    assert_eq!(value(&held, "a:b/k"), Some(2));
}

#[test]
fn a_take_in_the_middle_of_a_tick_gives_nobody_a_new_share() {
    let (worlds, world) = worlds();
    let fetch = |n: usize| worlds.fetch(&BY, world, vec![[0, 0]; n]);
    fetch(60).unwrap();
    let _ = worlds.take_ops();
    assert!(fetch(60).is_err(), "the same tick");
    worlds.wake_later(&BY).unwrap();
    worlds.wake_later(&BY).unwrap();
    assert_eq!(worlds.take_ops().len(), 1, "one while it waits");
    worlds.wake_later(&BY).unwrap();
    assert_eq!(worlds.take_ops().len(), 1, "the first one was delivered");
    let _ = worlds.take();
    fetch(60).unwrap();
}

#[test]
fn changes_of_one_plugin_keep_their_order_across_takes() {
    let (worlds, _) = worlds();
    let wake = |plugin: &str| Op::Wake(plugin.to_owned());
    for (by, name) in [("b:b", "1"), ("a:a", "2")] {
        worlds
            .push(&Sender::outside_a_call(by), wake(name))
            .unwrap();
    }
    let _ = worlds.take();
    for (by, name) in [("b:b", "3"), ("a:a", "4"), ("b:b", "5")] {
        worlds
            .push(&Sender::outside_a_call(by), wake(name))
            .unwrap();
    }
    let order: Vec<_> = worlds
        .take()
        .into_iter()
        .map(|(_, op)| match op {
            Op::Wake(name) => name,
            _ => String::new(),
        })
        .collect();
    assert_eq!(order, ["4", "3", "5"]);
}
