//! Jukeboxes that play, as vanilla's `JukeboxSongPlayer` does: while a song runs, the jukebox
//! gives a signal, which holds the hoppers beside it.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

use super::Store;
use crate::kernel::inventory::container::Kind;
use crate::model::item::{ContainerData, Song};

/// Level events: a song starts, the data is its number; and a jukebox falls silent.
const PLAY: i32 = 1010;
const STOP: i32 = 1011;

/// How often the block entity is told how long the song has played, so that it goes on after
/// the chunk is loaded again.
const SAVE_EVERY: u32 = 20;

/// The song of one jukebox.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Playing {
    pub(super) song: Song,
    pub(super) ticks: u32,
}

/// The song of the disc in `data`.
pub(super) fn song_of(data: &ContainerData) -> Option<Song> {
    data.items.first().and_then(|(_, stack)| stack.kind.song)
}

/// A disc was put into the jukebox at `pos`, or taken out of it.
pub(super) fn written<S: Store + ?Sized>(store: &mut S, pos: Pos, data: &ContainerData) {
    let song = song_of(data);
    let Some(chunks) = store.chunks() else {
        return;
    };
    let was_playing = match song {
        Some(song) => {
            chunks
                .live
                .jukeboxes
                .insert(pos, Playing { song, ticks: 0 });
            false
        }
        None => chunks.live.jukeboxes.remove(&pos).is_some(),
    };
    let has_record = if song.is_some() { "true" } else { "false" };
    let state = chunks
        .registry()
        .and_then(|r| r.state_id_or_default("minecraft:jukebox", &[("has_record", has_record)]));
    keep(store, pos, song.map(|_| 0));
    if let Some(state) = state {
        store.set_record(pos, state);
    }
    match song {
        Some(song) => {
            level(store, pos, PLAY, song.id);
            store.signal_changed(pos);
        }
        None if was_playing => level(store, pos, STOP, 0),
        None => {}
    }
}

/// One tick of the jukebox at `pos`.
pub(super) fn advance<S: Store + ?Sized>(store: &mut S, pos: Pos) {
    let Some(chunks) = store.chunks() else {
        return;
    };
    // A jukebox that was broken falls silent.
    let there = is_jukebox(chunks, pos);
    let Some(playing) = chunks.live.jukeboxes.get_mut(&pos) else {
        return;
    };
    // As vanilla, the end is looked for before the tick is counted.
    let done = playing.ticks >= playing.song.ticks;
    playing.ticks += 1;
    let ticks = playing.ticks;
    if !there || done {
        chunks.live.jukeboxes.remove(&pos);
        if there {
            keep(store, pos, None);
        }
        level(store, pos, STOP, 0);
        store.signal_changed(pos);
    } else if ticks % SAVE_EVERY == 0 {
        keep(store, pos, Some(ticks));
    }
}

fn is_jukebox(chunks: &crate::kernel::chunks::WorldChunks, pos: Pos) -> bool {
    let name = chunks
        .state(pos)
        .and_then(|s| chunks.registry()?.block_name(s));
    name.and_then(Kind::of) == Some(Kind::Jukebox)
}

/// Writes how long the song has played into the block entity.
fn keep<S: Store + ?Sized>(store: &mut S, pos: Pos, ticks: Option<u32>) {
    let items = store.items();
    let Some((format, (entity, _))) = items.format.as_ref().zip(Kind::Jukebox.entity()) else {
        return;
    };
    let Some(chunks) = store.chunks() else {
        return;
    };
    let old = chunks.block_entity(pos).unwrap_or_default().to_vec();
    let mut data = format.read(&items.table, &old);
    data.song_ticks = ticks;
    chunks.set_block_entity(pos, format.write(&old, entity, &data));
}

fn level<S: Store + ?Sized>(store: &mut S, pos: Pos, event: i32, data: i32) {
    store.effect(pos, Effect::Level { event, data });
}
