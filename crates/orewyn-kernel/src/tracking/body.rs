//! What others see a player's body do: what it holds and wears, its arm swings and the cracks in
//! the block that it mines
//! ([ADR-0256](../../../../docs/adr/ADR-0256-equipment-swings-and-cracks.md)).

mod split;
use std::collections::{BTreeMap, BTreeSet};

use super::outbox::Outbox;
use super::redescribed::Redescribed;
use super::scene::{Player, Scene};
use super::source::Source;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{GEAR_SLOTS, ItemStack};
use crate::model::{EquipmentSlot, Equipped, Hand, Hurt, SwingAnimation, Tracked};
use orewyn_shared::world::behaviour::Pos;

/// What a player holds and wears, in the order of [`GEAR_SLOTS`].
pub(super) type Worn = [Option<ItemStack>; GEAR_SLOTS.len()];

/// The slots of `worn` that hold something.
fn filled_slots(worn: &Worn) -> Vec<Equipped> {
    let slots = GEAR_SLOTS.iter().zip(worn);
    slots
        .filter(|(_, stack)| stack.is_some())
        .map(|(&slot, stack)| (slot, stack.clone()))
        .collect()
}

/// Vanilla shows cracks to players nearer than this to the block.
const CRACKS_SEEN: f64 = 32.0;

/// The cracks that clients were told of.
#[derive(Debug)]
struct Crack {
    block: Pos,
    stage: u8,
    told: BTreeSet<EntityId>,
}

/// What tracking keeps about bodies between ticks.
#[derive(Debug, Default)]
pub(super) struct Bodies {
    worn: BTreeMap<EntityId, Worn>,
    /// What the armour stands hold and wear.
    pub(super) stands: BTreeMap<EntityId, Worn>,
    /// The slots that an armour stand got since the last tick.
    pub(super) dressed: Vec<(EntityId, Equipped)>,
    pub(super) redescribed: Redescribed,
    /// The slots that changed in this tick.
    changed: BTreeMap<EntityId, Vec<Equipped>>,
    /// The arms that swung since the last tick: one swing for each, however many the client
    /// sent.
    pub(super) swings: BTreeSet<(EntityId, bool)>,
    /// The swings that plugins asked for, which a player also sees of itself.
    pub(super) asked: Vec<(EntityId, Hand, SwingAnimation)>,
    cracks: BTreeMap<EntityId, Crack>,
    /// The hurts since the last tick.
    pub(super) hurts: Vec<(EntityId, Hurt)>,
    /// Who died since the last tick.
    pub(super) deaths: Vec<EntityId>,
}

impl Bodies {
    /// The slot at `index` of [`Worn`].
    pub(super) fn slot(index: usize) -> Option<EquipmentSlot> {
        GEAR_SLOTS.get(index).copied()
    }

    /// What a player wears on its head.
    pub(super) fn head(&self, id: EntityId) -> Option<&ItemStack> {
        self.worn.get(&id)?[5].as_ref()
    }

    /// The filled slots of a player, for a client that starts to see it.
    pub(super) fn filled(&self, id: EntityId) -> Vec<Equipped> {
        let worn = self.worn.get(&id).or_else(|| self.stands.get(&id));
        worn.map(filled_slots).unwrap_or_default()
    }

    /// Tells the viewers of the entities of one world what changed about their bodies.
    pub(super) fn tell(&self, scene: &Scene, tracker: &Tracker, out: &mut Outbox) {
        for (&id, slots) in &self.changed {
            out.watched(scene, tracker, id, || {
                let slots = slots.clone();
                Tracked::Equipment { id: id.0, slots }
            });
        }
        self.redescribed.tell(scene, tracker, out);
        for (id, hurt) in &self.hurts {
            out.watched(scene, tracker, *id, || {
                let hurt = hurt.clone();
                Tracked::Hurt { id: id.0, hurt }
            });
        }
        for &id in &self.deaths {
            out.watched(scene, tracker, id, || Tracked::Died(id.0));
        }
        self.tell_swings(scene, tracker, out);
    }
}

impl State {
    /// What a client that starts to see an entity is told of its slots.
    pub(super) fn slots_seen(&self, id: EntityId, source: Option<&Source>) -> Vec<Equipped> {
        if let Some(Source::Npc(_, npc)) = source {
            return npc.equipment.clone();
        }
        let gear = self.entities.all.get(&id).and_then(|e| e.gear.as_deref());
        gear.map_or_else(
            || self.tracking.bodies.filled(id),
            |g| filled_slots(&g.items),
        )
    }

    /// Tells the viewers of an entity that `slot` of it now holds `stack`.
    pub(crate) fn show_gear(
        &mut self,
        id: EntityId,
        slot: EquipmentSlot,
        stack: Option<ItemStack>,
    ) {
        self.tracking.bodies.dressed.push((id, (slot, stack)));
    }

    /// Finds the slots that changed since the last tick.
    pub(super) fn update_worn(&mut self, players: &[Player]) {
        let bodies = &mut self.tracking.bodies;
        bodies.changed.clear();
        bodies.redescribed.turn();
        for (id, slot) in std::mem::take(&mut bodies.dressed) {
            bodies.changed.entry(id).or_default().push(slot);
        }
        // Changed in place, so that a tick in which nobody changes gear allocates nothing.
        for p in players {
            let inventory = self.inventories.players.get(&p.entity);
            let worn = bodies.worn.entry(p.entity).or_default();
            for (&slot, old) in GEAR_SLOTS.iter().zip(worn) {
                let now = inventory.and_then(|i| i.shown(slot));
                if old.as_ref() != now {
                    *old = now.cloned();
                    let changed = bodies.changed.entry(p.entity).or_default();
                    changed.push((slot, old.clone()));
                }
            }
        }
        // Every player has an entry now, so more of them means that one is gone.
        if bodies.worn.len() > players.len() {
            let here = |id: &EntityId| players.binary_search_by_key(id, |p| p.entity).is_ok();
            bodies.worn.retain(|id, _| here(id));
        }
    }

    /// Tells who is near a mined block how far it is. Goes before the trackers run, so that the
    /// end of the cracks reaches a client ahead of the miner's removal.
    pub(super) fn show_cracks(&mut self, players: &[Player], out: &mut Outbox) {
        let mining: BTreeMap<EntityId, (Pos, u8)> = self
            .crack_stages()
            .map(|(id, block, stage)| (id, (block, stage)))
            .collect();
        let stopped = self
            .tracking
            .bodies
            .cracks
            .extract_if(.., |id, _| !mining.contains_key(id));
        for (id, crack) in stopped {
            for client in crack.told {
                let (id, block, stage) = (id.0, crack.block, None);
                out.first(client).push(Tracked::Cracks { id, block, stage });
            }
        }
        for (id, (block, stage)) in mining {
            let near = self.near(players, id, block);
            let crack = self
                .tracking
                .bodies
                .cracks
                .entry(id)
                .or_insert_with(|| Crack {
                    block,
                    stage,
                    told: BTreeSet::new(),
                });
            let moved = (crack.block, crack.stage) != (block, stage);
            (crack.block, crack.stage) = (block, stage);
            for client in near {
                if crack.told.insert(client) || moved {
                    let stage = Some(stage);
                    out.then(
                        client,
                        Tracked::Cracks {
                            id: id.0,
                            block,
                            stage,
                        },
                    );
                }
            }
        }
    }

    /// The players who see `miner` and are near `block`.
    fn near(&self, players: &[Player], miner: EntityId, block: Pos) -> Vec<EntityId> {
        let mob = || Some(self.entities.all.get(&miner)?.world());
        let Some(tracker) = self
            .members
            .get(&miner)
            .or_else(mob)
            .and_then(|w| self.tracking.trackers.get(w))
        else {
            return Vec::new();
        };
        let [x, y, z] = block.map(f64::from);
        let close = |p: &&Player| {
            let at = p.position;
            let (dx, dy, dz) = (at.x - x, at.y - y, at.z - z);
            dx * dx + dy * dy + dz * dz < CRACKS_SEEN * CRACKS_SEEN
        };
        let seen = tracker.watchers(miner);
        players
            .iter()
            .filter(close)
            .map(|p| p.entity)
            .filter(|p| seen.contains(p))
            .collect()
    }
}
