//! What a baby is and takes from its parents, and a spawn egg used on a mob of its own type:
//! a baby of that mob appears where it stands, as in vanilla 26.4.1.
//!
//! `ponytail:` a villager's baby is always of the biome's type, a kit never of the biome's
//! coat, and a fox's kit does not trust the player. Upgrade path: with breeding of
//! villagers, coats of breeding and the trust of foxes.

use orewyn_shared::world::mobs::{Life, is_horse_kin};
use orewyn_shared::world::ticks::TickRandom;

use super::breeding::{BABY, OWN};
use super::shearing::SHORN;
use super::taming::{FLAGS, HORSE_TAMED};
use super::zombies::FOR_GOOD;
use super::{Entity, living_size};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::spawners::egg_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::AGEABLE;
use crate::model::{GameMode, Hand, Metadata, MetadataValue};

const SALT: u64 = 0x6F66_6673;
/// The metadata index of an axolotl that plays dead.
const PLAYING_DEAD: u8 = 19;
/// The types of [`AGEABLE`] that an egg gets no young one of.
const BARREN: [&str; 4] = [
    "camel_husk",
    "parrot",
    "wandering_trader",
    "zombie_nautilus",
];
/// The monsters whose baby stays one.
const STAYS: [&str; 8] = [
    "drowned",
    "frostbite",
    "husk",
    "piglin",
    "zoglin",
    "zombie",
    "zombie_villager",
    "zombified_piglin",
];

/// Whether a baby of the type grows up.
fn grows(kind: &str) -> bool {
    // ponytail: the sulfur cube is not in `AGEABLE`, so data cannot make one a baby.
    // Upgrade path: its entry there, with a test of `summon`.
    let ageable = kind == "sulfur_cube" || AGEABLE.contains(&kind);
    ageable && !STAYS.contains(&kind) && !BARREN.contains(&kind)
}

/// The type of the baby of two animals: the one that the mind asks for, else that of both.
/// `None` is for a pair with no baby, and for a type that is not a mob.
pub(super) fn baby_kind(
    first: &Entity,
    second: &Entity,
    asked: Option<&str>,
) -> Option<EntityKind> {
    let Some(asked) = asked else {
        return (first.kind == second.kind).then_some(first.kind);
    };
    let name = asked.strip_prefix("minecraft:").unwrap_or(asked);
    living_size(name)?;
    EntityKind::by_name(name)
}

/// What a baby takes from the parent that it is like.
pub(super) fn inherited(like: &Entity) -> Vec<Metadata> {
    let kind = like.kind.info().map_or("", |k| k.name);
    let (sheep, horse) = (kind == "sheep", is_horse_kin(kind));
    let mut metadata = like.metadata.clone();
    // An axolotl's baby does not play dead because its parent does.
    let plays_dead = |index: u8| kind == "axolotl" && index == PLAYING_DEAD;
    metadata.retain(|(index, _)| *index >= OWN && *index != BABY && !plays_dead(*index));
    for (index, value) in &mut metadata {
        let MetadataValue::Byte(bits) = value else {
            continue;
        };
        if sheep && *index == SHORN.0 {
            *bits &= !SHORN.1;
        }
        // Only an owner shows a baby tamed, and `born_tamed` gives it that.
        if horse && *index == FLAGS {
            *bits &= !HORSE_TAMED;
        }
    }
    metadata
}

/// What a baby takes from the looks of the parent: not what the parent is doing.
fn looks_of(parent: &Entity, kind: &str) -> Vec<Metadata> {
    let mut looks = inherited(parent);
    // Whether it is rolled up, sits, trusts or carries nectar, and the size of a grown cube.
    let doing = match kind {
        "armadillo" | "bee" | "ocelot" | "sulfur_cube" => Some(18),
        "fox" => Some(19),
        _ => None,
    };
    looks.retain(|(index, _)| Some(*index) != doing);
    looks
}

impl Entity {
    /// Makes a mob that another turned into as old as that one was, if its type has babies.
    pub(super) fn keep_age(&mut self, old: Life) {
        let Some(kind) = self.kind.info().map(|k| k.name) else {
            return;
        };
        let forever = old.age == FOR_GOOD.age;
        let life = match (STAYS.contains(&kind), old.is_baby()) {
            (true, true) => FOR_GOOD,
            (true, false) => Life::default(),
            (false, true) if forever => Life::newborn(),
            (false, _) => old,
        };
        if STAYS.contains(&kind) || kind == "sulfur_cube" || AGEABLE.contains(&kind) {
            self.grown_to(life);
        }
    }
}

impl State {
    /// Makes a summoned animal the baby that a negative `age` says, if its type grows up.
    pub(crate) fn set_young(&mut self, id: EntityId, age: i32) {
        let young = self.entities.all.get_mut(&id);
        let young = young.filter(|e| e.kind.info().is_some_and(|k| grows(k.name)));
        if let Some(e) = young.filter(|_| age < 0) {
            e.grown_to(Life { age, love: 0 });
        }
    }

    /// Returns whether a spawn egg in the hand made a baby of the mob `target`, whose type
    /// the egg is of. Creative mode keeps the egg.
    pub(super) fn egg_on_mob(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let grows = grows(used.kind);
        let Some((slot, item)) = used.held else {
            return false;
        };
        let stack = self.inventory(player).own.get(slot);
        let egg = stack.and_then(|s| egg_of(s.as_ref()?));
        let Some((_, data)) = egg.filter(|(kind, _)| kind == used.kind) else {
            return false;
        };
        let Some(parent) = self.entities.all.get(&target) else {
            return false;
        };
        if !grows && !STAYS.contains(&used.kind) {
            return false;
        }
        let wild = self.mob_rules(&used.world, used.kind).wild_young;
        let (position, tame) = (parent.position, parent.tame.filter(|_| !wild));
        // A villager's baby has no profession, and monsters take nothing over.
        let looks = (grows && used.kind != "villager").then(|| looks_of(parent, used.kind));
        let Some(id) = self.egg_mob(&used.world, used.kind, position, 0.0) else {
            return false;
        };
        if let Some(baby) = self.entities.all.get_mut(&id) {
            if let Some(looks) = looks {
                baby.metadata.retain(|(index, _)| *index < OWN);
                baby.metadata.extend(looks);
                baby.new_kid(&mut TickRandom::new(&[SALT, self.tick, id.0]));
            }
            if grows {
                baby.natural = None;
                baby.grown_to(Life::newborn());
            } else {
                baby.grown_to(FOR_GOOD);
            }
            baby.born_tamed(tame);
        }
        if let Some(data) = data {
            self.dress_from_egg(id, used.kind, &data);
        }
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, &item);
        }
        self.swing(player, hand);
        true
    }
}
