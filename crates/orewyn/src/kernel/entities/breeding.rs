//! Feeding animals, their age and their babies. What an animal eats is the mob's
//! ([`orewyn_shared::world::mobs::NativeMobs`]), and how it ages and loves is
//! [`Life`].
//!
//! `ponytail:` a baby is half the box of its type, and takes the values of one parent, so a
//! lamb gets no mix of the dyes of both. Upgrade path: the baby dimensions with the report of the
//! sizes.

use crate::kernel::entities::Role;
use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::mobs::{Life, is_horse_kin};
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::shearing::SHORN;
use super::taming::{FLAGS, HORSE_TAMED};
use super::{Entity, SPAWNED};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, GameMode, Hand, Metadata, MetadataValue};

/// The first metadata index after those of `Entity`, such as its name, which are its own.
pub(super) const OWN: u8 = 8;
/// The metadata index of the baby flag of a young animal.
const BABY: u8 = 16;
/// That of a piglin, whose first index says whether it stays a piglin.
const PIGLIN_BABY: u8 = 17;
/// The entity event that shows hearts.
const HEARTS: i8 = 18;
const SALT: u64 = 0x0062_7265_6564;

impl Entity {
    /// Shows it as old as it is, and gives it the box of that age.
    pub(super) fn grown_to(&mut self, life: Life) {
        self.life = life;
        let baby = life.is_baby();
        let piglin = self.kind.info().is_some_and(|k| k.name == "piglin");
        let index = if piglin { PIGLIN_BABY } else { BABY };
        self.describe(vec![(index, MetadataValue::Bool(baby))]);
        self.fit_body();
    }
}

/// What a baby takes from the parent that it is like.
pub(super) fn inherited(like: &Entity) -> Vec<Metadata> {
    let kind = like.kind.info().map_or("", |k| k.name);
    let sheep = kind == "sheep";
    let mut metadata = like.metadata.clone();
    metadata.retain(|(index, _)| *index >= OWN && *index != BABY);
    for (index, value) in &mut metadata {
        if let (true, MetadataValue::Byte(bits)) = (sheep && *index == SHORN.0, value) {
            *bits &= !SHORN.1;
        }
    }
    // A foal is born wild.
    for (index, value) in &mut metadata {
        if let MetadataValue::Byte(bits) = value
            && *index == FLAGS
            && is_horse_kin(kind)
        {
            *bits &= !HORSE_TAMED;
        }
    }
    metadata
}

impl State {
    /// A player uses an entity with `hand`: shears, a brush, a bucket or a bowl take what it
    /// gives, a water bucket scoops a fish up, a spawn egg makes a baby, an animal takes its food, and a cart does what
    /// its kind does. `queued` is the hotbar slot of a use that waited for the plugins.
    pub(crate) fn use_entity(
        &mut self,
        player: EntityId,
        target: u64,
        hand: Hand,
        queued: Option<u8>,
    ) {
        self.note_click(player, target, false);
        if !self.snip(player, EntityId(target), hand, queued)
            && !self.name_mob(player, EntityId(target), hand, queued)
            && !self.egg_on_mob(player, EntityId(target), hand, queued)
            && !self.use_leash(player, EntityId(target), hand, queued)
            && !self.click_mind(player, EntityId(target), hand, queued)
            && !self.handwork(player, EntityId(target), hand, queued)
            && !self.light_creeper(player, EntityId(target), hand, queued)
            && !self.scoop(player, EntityId(target), hand, queued)
            && !self.feed(player, EntityId(target), hand, queued)
            && !self.tame_or_order(player, EntityId(target), hand, queued)
            && !self.trade_with(player, EntityId(target), hand)
            && !self.use_placed(player, EntityId(target), hand, queued)
            && !self.use_boat(player, target)
            && !self.ride_mob(player, EntityId(target), hand, queued)
            && !self.mount_body(player, EntityId(target), hand, queued)
        {
            self.use_cart(player, target, hand, queued);
        }
    }

    /// Returns whether `target` is an animal that took the food in the hand.
    fn feed(&mut self, player: EntityId, target: EntityId, hand: Hand, queued: Option<u8>) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let mobs = self
            .chunks
            .get(&used.world)
            .and_then(|c| c.providers.mobs.as_ref());
        let held = used
            .held
            .filter(|(_, i)| mobs.is_some_and(|m| m.eats(used.kind, i)));
        let Some((slot, item)) = held else {
            return false;
        };
        let mode = self.mode_of(player);
        let love = self
            .mob_rules(&used.world, used.kind)
            .breeding
            .map(|b| b.love);
        let Some(e) = self.entities.all.get_mut(&target) else {
            return false;
        };
        let mut life = e.life;
        // A rolled up armadillo eats nothing.
        if e.is_curled() || !life.feed(love) {
            return false;
        }
        e.life = life;
        if !life.is_baby() {
            e.lover = Some(player);
            let world = e.world().clone();
            self.tracking.status(world, target, HEARTS);
        }
        self.goat_eats(target);
        if mode != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        true
    }

    /// One tick of the age and love of every animal that is simulated.
    pub(crate) fn tick_life(&mut self) {
        let mut living = self.entities.all.with(Role::Aging);
        living.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.simulates(e))
        });
        for id in living {
            if let Some(e) = self.entities.all.get_mut(&id) {
                let mut life = e.life;
                if life.tick() {
                    e.grown_to(life);
                } else {
                    e.life = life;
                }
            }
        }
    }

    /// The baby of `parent` and the animal with the UUID `mate`, if both are still in love.
    pub(super) fn breed(&mut self, parent: EntityId, mate: u128) {
        let Some((mate, other)) = self.entities.find(Uuid::from_u128(mate)) else {
            return;
        };
        let other_lover = other.lover;
        let ready = |e: &Entity| e.life.love > 0 && e.life.age == 0 && !e.wounds.is_dying();
        let (Some(first), Some(second)) =
            (self.entities.all.get(&parent), self.entities.all.get(&mate))
        else {
            return;
        };
        if parent == mate || first.kind != second.kind || !ready(first) || !ready(second) {
            return;
        }
        let Some(name) = first.kind.info().map(|k| k.name) else {
            return;
        };
        let Some(rules) = self.mob_rules(first.world(), name).breeding else {
            return;
        };
        let mut random = TickRandom::new(&[self.tick, SALT, parent.0]);
        let like = if random.next_below(2) == 0 {
            first
        } else {
            second
        };
        let mut metadata = inherited(like);
        // As in vanilla, the owner is that of the parent that starts it.
        let tame = first.tame.or(second.tame);
        let parents = first.attributes.zip(second.attributes).map(<[_; 2]>::from);
        let (world, kind, position) = (first.world().clone(), first.kind, first.position);
        // One rabbit in 20 has the coat of the place, not of a parent.
        if random.next_below(20) == 0
            && let Some(name @ "rabbit") = kind.info().map(|k| k.name)
        {
            for coat in self.coat_at(&world, name, position, random.next_u64()) {
                metadata.retain(|(index, _)| *index != coat.0);
                metadata.push(coat);
            }
        }
        let lover = first.lover.or(other_lover);
        let hash = first.uuid.as_u64_pair().1 ^ self.tick.rotate_left(32) ^ SALT;
        let id = self.staged.spawn(&mut self.store, &world);
        let mut baby = Entity::new(
            world.clone(),
            Uuid::from_u64_pair(hash, id.0),
            kind,
            position,
        );
        baby.metadata = metadata;
        baby.born_tamed(tame);
        baby.parents = parents;
        baby.new_kid(&mut random);
        baby.grown_to(Life::born(rules.growth));
        self.entities.add(id, baby);
        self.raise_entity(SPAWNED, id);
        for parent in [parent, mate] {
            if let Some(e) = self.entities.all.get_mut(&parent) {
                e.life.bred(rules.rest);
                e.lover = None;
                self.tracking.status(world.clone(), parent, HEARTS);
            }
        }
        if self.rules_of(&world).bool(MOB_DROPS) {
            let [least, most] = rules.experience;
            let experience = least + random.next_below(most - least + 1);
            self.award_experience(&world, position, experience);
        }
        if let (Some(player), Some(kind)) = (lover, kind.info()) {
            self.custom(player, "minecraft:animals_bred", 1);
            let kind = format!("minecraft:{}", kind.name);
            self.deed(player, || Deed::BredAnimals(kind));
        }
    }
}
