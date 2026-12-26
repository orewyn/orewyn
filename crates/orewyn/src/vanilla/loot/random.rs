//! The random calls loot makes, and vanilla's named random sequences
//! ([ADR-0125](../../../docs/adr/ADR-0125-loot-random-sources.md)).

use std::collections::BTreeMap;

use crate::vanilla::worldgen::random::{RandomSource, XoroshiroRandom};
use md5::{Digest, Md5};

use crate::vanilla::loot::item::Id;

/// The calls loot makes on a random source. Every [`RandomSource`] has them.
pub trait LootRandom {
    /// `nextInt(bound)`.
    fn int(&mut self, bound: i32) -> i32;
    /// `nextFloat()`.
    fn float(&mut self) -> f32;
    /// `nextBoolean()`.
    fn boolean(&mut self) -> bool;
}

impl<R: RandomSource> LootRandom for R {
    fn int(&mut self, bound: i32) -> i32 {
        self.next_int_bounded(bound)
    }

    fn float(&mut self) -> f32 {
        self.next_float()
    }

    fn boolean(&mut self) -> bool {
        self.next_boolean()
    }
}

/// `Mth.nextInt`: `min..=max`, and no draw when there is nothing to choose.
pub(crate) fn between(random: &mut dyn LootRandom, min: i32, max: i32) -> i32 {
    if min >= max {
        return min;
    }
    random
        .int(max.wrapping_sub(min).wrapping_add(1))
        .wrapping_add(min)
}

/// A random element's index in a list of `len`; `None` when it is empty.
pub(crate) fn pick(random: &mut dyn LootRandom, len: usize) -> Option<usize> {
    let bound = i32::try_from(len).ok().filter(|n| *n > 0)?;
    usize::try_from(random.int(bound)).ok()
}

/// `Util.shuffle`.
pub(crate) fn shuffle<T>(random: &mut dyn LootRandom, list: &mut [T]) {
    for i in (1..list.len()).rev() {
        if let Some(j) = pick(random, i + 1) {
            list.swap(i, j);
        }
    }
}

const GOLDEN: i64 = -7_046_029_254_386_353_131;
const SILVER: i64 = 7_640_891_576_956_012_809;

/// `RandomSupport.mixStafford13`.
// ponytail: a copy of the private function in `crate::vanilla::worldgen::random`, which
// another change is rewriting. Upgrade path: export it from there and delete this.
fn mix(z: i64) -> i64 {
    let shift = |z: i64, by: u32| z ^ z.cast_unsigned().wrapping_shr(by).cast_signed();
    let z = shift(z, 30).wrapping_mul(-4_658_895_280_553_007_687);
    let z = shift(z, 27).wrapping_mul(-7_723_592_293_110_705_685);
    shift(z, 31)
}

/// `RandomSequence`: the source of the sequence `name` in a world.
fn sequence(seed: i64, name: Option<&str>) -> XoroshiroRandom {
    let mut lo = seed ^ SILVER;
    let mut hi = lo.wrapping_add(GOLDEN);
    if let Some(name) = name {
        let digest: [u8; 16] = Md5::digest(name.as_bytes()).into();
        let whole = u128::from_be_bytes(digest);
        let half = |value: u128| {
            let bytes = u64::try_from(value & u128::from(u64::MAX)).unwrap_or_default();
            bytes.cast_signed()
        };
        lo ^= half(whole >> 64);
        hi ^= half(whole);
    }
    XoroshiroRandom::from_halves(mix(lo), mix(hi))
}

/// `RandomSequences`: one source for each sequence ID a world has used.
///
/// The map grows by one for each sequence ID, so the loaded tables bound it.
// ponytail: the states are not saved. Upgrade path: `XoroshiroRandom` exposes its
// two state words, and the world save keeps them by sequence ID.
#[derive(Debug)]
pub struct RandomSequences {
    world_seed: i64,
    salt: i32,
    include_world_seed: bool,
    include_id: bool,
    sequences: BTreeMap<Id, XoroshiroRandom>,
}

impl RandomSequences {
    /// The sequences of a world with `world_seed` and vanilla's default settings.
    #[must_use]
    pub fn new(world_seed: i64) -> Self {
        Self::with_settings(world_seed, 0, true, true)
    }

    /// The sequences with the settings of `/random reset`.
    #[must_use]
    pub fn with_settings(
        world_seed: i64,
        salt: i32,
        include_world_seed: bool,
        include_id: bool,
    ) -> Self {
        Self {
            world_seed,
            salt,
            include_world_seed,
            include_id,
            sequences: BTreeMap::new(),
        }
    }

    /// The source of the sequence `id`, made on first use.
    pub fn get(&mut self, id: &Id) -> &mut XoroshiroRandom {
        let world = if self.include_world_seed {
            self.world_seed
        } else {
            0
        };
        let seed = world ^ i64::from(self.salt);
        let name = self.include_id.then_some(&**id);
        self.sequences
            .entry(Id::clone(id))
            .or_insert_with(|| sequence(seed, name))
    }
}
