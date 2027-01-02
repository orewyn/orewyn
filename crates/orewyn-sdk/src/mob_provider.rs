//! The mobs of a world, run by a plugin that provides `orewyn:mobs/api`. The bodies belong to
//! the instance. The plugin keeps the minds, and this module keeps them for it. The plugin
//! needs the permission `host:mobs/ground`. A mind also changes how its mob looks, with the
//! `looks` of its [`MobAction`](crate::chunks::mobs::MobAction).
//!
//! Each `MobType` carries its `MobRules`: how it breeds, is tamed, healed, sheared and brushed,
//! grazes and lays. A type without a rule does not do it. The rules also hold the gear of a new mob. A
//! `MobType` names the loose items that its mind takes and the clicks that it answers.
//!
//! ```rust,ignore
//! #[orewyn::provides("orewyn:mobs/api@0.1")]
//! impl Herd {
//!     fn types(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
//!         let cow = MobType { kind: "cow".into(), leashes: true, ..MobType::default() };
//!         Ok(orewyn::mob_provider::types(&[cow]))
//!     }
//!
//!     fn spawns(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
//!         let cows = SpawnList {
//!             place: SpawnPlace::Biome("minecraft:plains".into()),
//!             category: Category::Creature,
//!             mobs: vec![ListedMob { kind: "cow".into(), weight: 8, group: (4, 4) }],
//!         };
//!         Ok(orewyn::mob_provider::spawns(&[cows]))
//!     }
//!
//!     fn think(&mut self, world: WorldHandle, mobs: Vec<u8>) -> Result<Vec<u8>, String> {
//!         self.minds.think(world, &mobs, |_kind, seed| Some(Box::new(Wander::new(seed))))
//!     }
//! }
//! ```

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
#[cfg(orewyn_worlds)]
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::db::encode;
use orewyn_shared::world::mobs::{MobMind, MobType, SpawnList};
#[cfg(orewyn_worlds)]
use orewyn_shared::world::{
    BlockPos,
    db::decode,
    mobs::{MobAnswer, MobBatch, MobWorld},
    paths::{FoundPath, PathQuery},
};

/// A mind that no call asked about for this many calls is dropped: its mob is gone or far.
#[cfg(orewyn_worlds)]
const FORGOTTEN_AFTER: u64 = 1_200;

/// The answer of `types`.
#[must_use]
pub fn types(mobs: &[MobType]) -> Vec<u8> {
    encode(&mobs.to_vec())
}

/// The answer of `spawns`.
#[must_use]
pub fn spawns(lists: &[SpawnList]) -> Vec<u8> {
    encode(&lists.to_vec())
}

#[cfg(orewyn_worlds)]
struct Ground(crate::world::host::types::handles::WorldHandle);

#[cfg(orewyn_worlds)]
impl Ground {
    fn is(&self, BlockPos { x, y, z }: BlockPos, bit: u8) -> bool {
        crate::world::host::mobs::ground::block(self.0, x, y, z).is_ok_and(|b| b & (1 << bit) != 0)
    }
}

#[cfg(orewyn_worlds)]
impl MobWorld for Ground {
    fn find_path(&mut self, query: &PathQuery) -> Option<FoundPath> {
        let found = crate::world::host::mobs::ground::find_path(self.0, &encode(query)).ok()?;
        decode(&found)
    }

    fn solid(&self, block: BlockPos) -> bool {
        self.is(block, 0)
    }

    fn water(&self, block: BlockPos) -> bool {
        self.is(block, 1)
    }

    fn wooden_door(&self, block: BlockPos) -> bool {
        self.is(block, 2)
    }

    fn grazeable(&self, block: BlockPos) -> bool {
        self.is(block, 3)
    }
}

/// The minds of a plugin's mobs, by the instance's number of each.
///
/// They are in the plugin's memory: after a trap the new copy starts them again.
#[derive(Debug, Default)]
#[cfg_attr(
    not(orewyn_worlds),
    expect(dead_code, reason = "only worlds have mobs")
)]
pub struct Minds {
    calls: u64,
    minds: BTreeMap<u64, (u64, Box<dyn MobMind>)>,
}

impl Minds {
    /// The answer of `think`: [`Minds::think_batch`] over the bytes of the contract.
    ///
    /// # Errors
    /// When the bytes are not a batch.
    #[cfg(orewyn_worlds)]
    pub fn think(
        &mut self,
        world: crate::world::host::types::handles::WorldHandle,
        batch: &[u8],
        new: impl FnMut(&str, u64) -> Option<Box<dyn MobMind>>,
    ) -> Result<Vec<u8>, String> {
        let batch: MobBatch = decode(batch).ok_or("the mobs are not valid")?;
        Ok(encode(&self.think_batch(world, &batch, new)))
    }

    /// Each mob of the batch chooses with its mind, which `new` makes from its type and seed
    /// when it has none. A mob for which `new` answers `None` stands still.
    ///
    /// A plugin that changes the batch before its minds run, or their answers after, calls this
    /// and reads and writes the bytes once.
    #[cfg(orewyn_worlds)]
    #[must_use]
    pub fn think_batch(
        &mut self,
        world: crate::world::host::types::handles::WorldHandle,
        batch: &MobBatch,
        mut new: impl FnMut(&str, u64) -> Option<Box<dyn MobMind>>,
    ) -> Vec<MobAnswer> {
        self.calls += 1;
        let mut ground = Ground(world);
        let mut answers = Vec::new();
        for mob in &batch.mobs {
            if !self.minds.contains_key(&mob.number) {
                let Some(mind) = new(&mob.kind, mob.seed) else {
                    continue;
                };
                self.minds.insert(mob.number, (self.calls, mind));
            }
            if let Some((seen, mind)) = self.minds.get_mut(&mob.number) {
                *seen = self.calls;
                answers.push(MobAnswer {
                    number: mob.number,
                    action: mind.tick(batch.senses(mob), &mut ground),
                });
            }
        }
        let now = self.calls;
        if now.is_multiple_of(FORGOTTEN_AFTER) {
            self.minds
                .retain(|_, (seen, _)| now - *seen < FORGOTTEN_AFTER);
        }
        answers
    }
}
