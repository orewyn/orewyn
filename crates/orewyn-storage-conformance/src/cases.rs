//! The cases of the suite, but for the crash.

use orewyn_model::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::{Chunk, ChunkPos, Preset};

use crate::folder::Folder;
use crate::sample::{POSITIONS, assert_same, chunk};
use crate::{Part, Subject, WORLD, overworld};

fn load(storage: &dyn WorldStorage, positions: &[ChunkPos]) -> Vec<Option<Chunk>> {
    let loaded = storage.load(WORLD, positions).unwrap();
    assert_eq!(
        loaded.len(),
        positions.len(),
        "one answer for each position"
    );
    loaded
}

fn sorted(mut positions: Vec<ChunkPos>) -> Vec<ChunkPos> {
    positions.sort_unstable();
    positions
}

pub(crate) fn a_new_world_is_empty(subject: &Subject<'_>) {
    let folder = Folder::new(subject);
    let (storage, meta) = folder.open(subject);
    assert_eq!(
        meta,
        WorldMeta::default(),
        "a new world has no seed and no spawn"
    );
    let loaded = load(&*storage, &POSITIONS);
    assert!(
        loaded.iter().all(Option::is_none),
        "a new world has no chunks"
    );
    assert_eq!(
        storage.chunks(WORLD).unwrap(),
        [],
        "a new world lists no chunks"
    );
    storage.close(WORLD).unwrap();
}

pub(crate) fn saved_chunks_come_back(subject: &Subject<'_>) {
    let folder = Folder::new(subject);
    let saved: Vec<Chunk> = POSITIONS.iter().map(|p| chunk(subject, *p)).collect();
    let (storage, _) = folder.open(subject);
    storage.save(WORLD, &saved).unwrap();
    storage.close(WORLD).unwrap();
    assert!(
        storage.load(WORLD, &POSITIONS).is_err(),
        "a closed world loads nothing"
    );

    let (storage, _) = folder.open(subject);
    let listed = storage.chunks(WORLD).unwrap();
    assert_eq!(
        sorted(listed),
        sorted(POSITIONS.to_vec()),
        "the stored chunks"
    );
    // A missing chunk between two stored ones keeps its place.
    let missing = ChunkPos { x: 5, z: 5 };
    let loaded = load(&*storage, &[POSITIONS[1], missing, POSITIONS[0]]);
    assert!(
        loaded[1].is_none(),
        "a chunk that was never saved is missing"
    );
    assert_same(&saved[1], loaded[0].as_ref().unwrap());
    assert_same(&saved[0], loaded[2].as_ref().unwrap());
    for (want, got) in saved.iter().zip(load(&*storage, &POSITIONS)) {
        assert_same(want, &got.unwrap());
    }
    storage.close(WORLD).unwrap();
}

pub(crate) fn a_second_save_replaces_a_chunk(subject: &Subject<'_>) {
    let folder = Folder::new(subject);
    let first: Vec<Chunk> = POSITIONS.iter().map(|p| chunk(subject, *p)).collect();
    folder.keep(subject, &first);
    let mut changed = first[0].clone();
    changed.set_block(3, 100, 3, subject.blocks[1]);
    changed.block_entities.make_mut().clear();
    folder.keep(subject, std::slice::from_ref(&changed));

    let (storage, _) = folder.open(subject);
    let loaded = load(&*storage, &POSITIONS[..2]);
    assert_same(&changed, loaded[0].as_ref().unwrap());
    assert_same(&first[1], loaded[1].as_ref().unwrap());
    storage.close(WORLD).unwrap();
}

pub(crate) fn the_seed_and_the_spawn_are_kept(subject: &Subject<'_>) {
    let folder = Folder::new(subject);
    let (storage, _) = folder.open(subject);
    let spawn = Some((8, 70, -8));
    storage
        .world_ready(WORLD, 424_242, spawn, &Preset::Normal)
        .unwrap();
    storage
        .save(WORLD, &[chunk(subject, POSITIONS[0])])
        .unwrap();
    storage.close(WORLD).unwrap();

    let (storage, meta) = folder.open(subject);
    let kept = WorldMeta {
        seed: Some(424_242),
        spawn,
        spawn_rotation: [0.0; 2],
    };
    let want = if subject.cannot.contains(&Part::Seed) {
        WorldMeta::default()
    } else {
        kept
    };
    assert_eq!(meta, want, "the seed and spawn after a restart");
    storage.close(WORLD).unwrap();
}

pub(crate) fn a_read_only_world_is_not_written(subject: &Subject<'_>) {
    let folder = Folder::new(subject);
    let read_only = (subject.provider)();
    let missing = read_only.open_read_only(WORLD, &folder.path, &overworld());
    assert!(
        missing.is_err(),
        "a world that is not there does not open read-only"
    );
    assert!(folder.files().is_empty(), "and nothing is created for it");

    let saved = chunk(subject, POSITIONS[0]);
    folder.keep(subject, std::slice::from_ref(&saved));
    let before = folder.files();
    let storage = (subject.provider)();
    storage
        .open_read_only(WORLD, &folder.path, &overworld())
        .unwrap();
    let loaded = load(&*storage, &POSITIONS[..1]);
    assert_same(&saved, loaded[0].as_ref().unwrap());
    let other = chunk(subject, POSITIONS[1]);
    assert!(
        storage.save(WORLD, &[other]).is_err(),
        "a save of a read-only world fails"
    );
    storage.close(WORLD).unwrap();
    assert_eq!(folder.files(), before, "a read-only world is not written");
}

pub(crate) fn a_part_is_kept_or_reported(subject: &Subject<'_>, part: Part) {
    if part == Part::Seed {
        return;
    }
    let folder = Folder::new(subject);
    let mut saved = chunk(subject, POSITIONS[1]);
    part.put(&mut saved);
    let (storage, _) = folder.open(subject);
    let reported = storage.losses(&saved);
    storage.save(WORLD, std::slice::from_ref(&saved)).unwrap();
    storage.close(WORLD).unwrap();

    let (storage, _) = folder.open(subject);
    let loaded = load(&*storage, &POSITIONS[1..2]).pop().flatten();
    let loaded_as = loaded.map(|got| part.of(&got));
    let kept = loaded_as.as_ref() == Some(&part.of(&saved));
    if subject.cannot.contains(&part) {
        assert!(
            !kept,
            "{part:?} is kept: take it off the list of what cannot be held"
        );
        assert!(
            !reported.is_empty(),
            "{part:?} is lost, and `losses` does not say so"
        );
    } else {
        assert!(kept, "{part:?} is lost: {loaded_as:?}");
        assert!(
            reported.is_empty(),
            "{part:?} is kept, and `losses` says {reported:?}"
        );
    }
    storage.close(WORLD).unwrap();
}
