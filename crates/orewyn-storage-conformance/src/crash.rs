//! A save that is killed: each chunk is afterwards as one save or another left it.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Write as _};
use std::process::{Command, Stdio};
use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use orewyn_model::wire::{Decode as _, Nbt, NbtCompound, encode_to_vec};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, ChunkPos};

use crate::folder::Folder;
use crate::sample::chunk;
use crate::{Subject, WORLD, overworld};

/// The world of the child process that saves until it is killed.
const CHILD: &str = "OREWYN_CONFORMANCE_CRASH_PATH";
const STARTED: &str = "conformance: saving";
const CHUNKS: i32 = 16;
/// The blocks of a chunk that all change in one save.
const CHANGING: i32 = 2048;
/// Bytes of each chunk that do not compress, so that a file is long to write and a kill lands
/// in the middle of it.
const BALLAST: usize = 64 << 10;

fn positions() -> Vec<ChunkPos> {
    (0..CHUNKS)
        .map(|i| ChunkPos { x: i % 4, z: i / 4 })
        .collect()
}

/// The `at`th changing block of the chunk, from height 0 up.
fn block_at(pos: ChunkPos, at: i32) -> BlockPos {
    BlockPos {
        x: pos.x * 16 + at % 16,
        y: at / 256,
        z: pos.z * 16 + at / 16 % 16,
    }
}

/// The chunks of one save. Every chunk of a save holds one of the two blocks and one ballast
/// throughout, and its size differs from save to save, so that a format has to move it.
fn round(subject: &Subject<'_>, n: usize) -> Vec<Chunk> {
    let chunks = positions().into_iter().enumerate().map(|(i, pos)| {
        let mut c = chunk(subject, pos);
        for at in 0..CHANGING {
            let block = block_at(pos, at);
            c.set_block(block.x, block.y, block.z, subject.blocks[n % 2]);
        }
        let len = BALLAST + (n * 7 + i) % 9 * 4096;
        c.block_entities = ballast(pos, n % 2, len).into();
        c
    });
    chunks.collect()
}

/// A block entity with `len` bytes of noise that says which of the two blocks it goes with.
fn ballast(pos: ChunkPos, kind: usize, len: usize) -> BTreeMap<BlockPos, BlockEntity> {
    let mut seed = u64::try_from(kind).unwrap() + 1;
    let noise = std::iter::repeat_with(|| {
        // Xorshift: any noise does.
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        i8::from_le_bytes([seed.to_le_bytes()[0]])
    });
    let data = NbtCompound::new()
        .with("id", Nbt::String("minecraft:chest".into()))
        .with("kind", Nbt::Int(i32::try_from(kind).unwrap()))
        .with("noise", Nbt::ByteArray(noise.take(len).collect()));
    let at = BlockPos {
        x: pos.x * 16,
        y: 0,
        z: pos.z * 16,
    };
    let nbt = encode_to_vec(&data);
    BTreeMap::from([(at, BlockEntity { pos: at, nbt })])
}

/// In the child process: saves round after round and never returns. In any other process it
/// does nothing.
pub(crate) fn write_until_killed(subject: &Subject<'_>) {
    let Ok(path) = std::env::var(CHILD) else {
        return;
    };
    let storage = (subject.provider)();
    storage.open(WORLD, &path, &overworld()).unwrap();
    // The rounds are made before the saving starts, so that the child spends its time in it.
    let rounds: Vec<Vec<Chunk>> = (0..4).map(|n| round(subject, n)).collect();
    for (n, chunks) in rounds.iter().cycle().enumerate() {
        storage.save(WORLD, chunks).unwrap();
        if n == 0 {
            let mut out = std::io::stdout();
            writeln!(out, "\n{STARTED}")
                .and_then(|()| out.flush())
                .unwrap();
        }
    }
}

// ponytail: a killed process leaves what it wrote in the page cache, so this finds writes in an
// order that a crash tears, not a missing sync. A power cut needs a file system that drops them.
pub(crate) fn a_killed_save_leaves_whole_chunks(subject: &Subject<'_>) {
    let thread = std::thread::current();
    let test = thread.name().filter(|name| *name != "main");
    let test = test.unwrap_or_else(|| panic!("run the suite on the thread of its test"));
    let folder = Folder::new(subject);
    for delay in [3, 7, 12, 20, 33, 50, 71, 90, 113, 140] {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([test, "--exact", "--nocapture", "--test-threads=2"])
            .env(CHILD, &folder.path)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let started = out.lines().any(|line| line.unwrap().contains(STARTED));
        assert!(started, "the child process ended before its first save");
        sleep_blocking(Duration::from_millis(delay));
        wait_for_a_write(&folder);
        let ended = child.try_wait().unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(ended, None, "the child process ended while it saved");
        assert_whole(subject, &folder);
    }
}

/// Returns as soon as a file of the world changes, so that the kill lands in a write. A format
/// whose writes do not show in sizes or times is killed after a second.
fn wait_for_a_write(folder: &Folder) {
    let before = folder.stamps();
    let end = SystemClock.now() + Duration::from_secs(1);
    while folder.stamps() == before && SystemClock.now() < end {
        std::hint::spin_loop();
    }
}

fn assert_whole(subject: &Subject<'_>, folder: &Folder) {
    let (storage, _) = folder.open(subject);
    let loaded = storage.load(WORLD, &positions()).unwrap();
    for (pos, got) in positions().into_iter().zip(loaded) {
        let got = got.unwrap_or_else(|| panic!("the crash lost the chunk {pos:?}"));
        let first = got.block(pos.x * 16, 0, pos.z * 16);
        let kind = subject.blocks.iter().position(|b| Some(*b) == first);
        let kind = kind.unwrap_or_else(|| panic!("the crash tore the chunk {pos:?}"));
        let entity = got.block_entities.values().next().unwrap();
        let data = NbtCompound::decode(&mut entity.nbt.as_slice()).unwrap();
        let saved = i32::try_from(kind).unwrap();
        assert_eq!(
            data.get("kind"),
            Some(&Nbt::Int(saved)),
            "a torn chunk {pos:?}"
        );
        for at in 0..CHANGING {
            let block = block_at(pos, at);
            let held = got.block(block.x, block.y, block.z);
            assert_eq!(held, first, "the crash tore the chunk {pos:?}");
        }
    }
    storage.close(WORLD).unwrap();
}
