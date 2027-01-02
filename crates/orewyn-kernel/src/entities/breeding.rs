//! The age of animals and their babies. How they age and love is [`Life`].
//!
//! `ponytail:` a baby takes the values of one parent, so a lamb gets no mix of the dyes of
//! both. Upgrade path: the dye that the recipes give for the two.

use crate::kernel::entities::Role;
use crate::kernel::entity_tracking::EntityKind;
use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::mobs::Life;
use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use super::offspring::{baby_kind, inherited};
use super::{Entity, SPAWNED};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::color_of;
use crate::model::{Deed, Hand, MetadataValue};

/// The first metadata index after those of `Entity`, such as its name, which are its own.
pub(super) const OWN: u8 = 8;
/// The metadata index of the baby flag of a young animal.
pub(super) const BABY: u8 = 16;
/// That of a piglin, whose first index says whether it stays a piglin.
const PIGLIN_BABY: u8 = 17;
/// The entity event that shows hearts.
pub(super) const HEARTS: i8 = 18;
const SALT: u64 = 0x0062_7265_6564;

impl Entity {
    /// Shows it as old as it is, and gives it the box of that age.
    pub(super) fn grown_to(&mut self, life: Life) {
        let was_baby = self.life.is_baby();
        self.life = life;
        let baby = life.is_baby();
        // As in vanilla, a sulfur cube gets a new size only as it turns young or grown.
        if baby != was_baby {
            self.size_sulfur_cube(if baby { 1 } else { 2 });
        }
        let piglin = self.kind.info().is_some_and(|k| k.name == "piglin");
        let index = if piglin { PIGLIN_BABY } else { BABY };
        self.describe(vec![(index, MetadataValue::Bool(baby))]);
        self.fit_body();
    }
}

impl State {
    /// A player uses an entity with `hand`: shears or a brush take what it
    /// gives, a spawn egg makes a baby, an animal takes its food, and a cart does what its
    /// kind does. `queued` is the hotbar slot of a use that waited for the plugins.
    pub(crate) fn use_entity(
        &mut self,
        player: EntityId,
        target: u64,
        (hand, height): (Hand, f32),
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
            && !self.resync_bucket(player, hand, queued)
            && !self.armor_pet(player, EntityId(target), hand, queued)
            && !self.feed(player, EntityId(target), hand, queued)
            && !self.tame_or_order(player, EntityId(target), hand, queued)
            && !self.use_placed(player, EntityId(target), (hand, height), queued)
            && !self.use_boat(player, target)
            && !self.ride_mob(player, EntityId(target), hand, queued)
            && !self.mount_body(player, EntityId(target), hand, queued)
        {
            self.use_cart(player, target, hand, queued);
        }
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

    /// Breeds `parent` with the animal that has the UUID `mate`, if both are still in love.
    /// Their baby is of the type `baby`, or of the type that both parents have. The breeding
    /// rule of `parent` counts for both, and can drop an item instead of the baby.
    pub(super) fn breed(&mut self, parent: EntityId, mate: u128, baby: Option<&str>) {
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
        if parent == mate || !ready(first) || !ready(second) {
            return;
        }
        let Some(kind) = baby_kind(first, second, baby) else {
            return;
        };
        let Some(name) = first.kind.info().map(|k| k.name) else {
            return;
        };
        let Some(rules) = self.mob_rules(first.world(), name).breeding else {
            return;
        };
        let mut random = TickRandom::new(&[self.tick, SALT, parent.0]);
        let lover = first.lover.or(other_lover);
        let (world, position) = (first.world().clone(), first.position);
        if let Some(item) = &rules.item {
            self.drop_off(&world, position, 0.0, item);
        } else {
            self.bear([parent, mate], kind, rules.growth, &mut random);
        }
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
            self.interacted(player, "animals_bred");
            let kind = format!("minecraft:{}", kind.name);
            self.deed(player, || Deed::BredAnimals(kind));
        }
    }

    /// Spawns the baby of two parents where the first one stands.
    fn bear(
        &mut self,
        [parent, mate]: [EntityId; 2],
        kind: EntityKind,
        growth: u32,
        random: &mut TickRandom,
    ) {
        let (Some(first), Some(second)) =
            (self.entities.all.get(&parent), self.entities.all.get(&mate))
        else {
            return;
        };
        // The baby takes after a parent of its own type: the values of another type mean
        // other things to it.
        let picked = if random.next_below(2) == 0 {
            [first, second]
        } else {
            [second, first]
        };
        let like = picked.into_iter().find(|e| e.kind == kind);
        let mut metadata = like.map(inherited).unwrap_or_default();
        // As in vanilla, the owner is that of the parent that starts it, but the rules of the
        // baby's type can have it born wild.
        let wild = kind
            .info()
            .is_some_and(|k| self.mob_rules(first.world(), k.name).wild_young);
        let tame = first.tame.or(second.tame).filter(|_| !wild);
        let parents = first.attributes.zip(second.attributes).map(<[_; 2]>::from);
        let color = |e: &Entity| color_of(e.kind.info()?.name, &e.metadata);
        let parent_colors = color(first).zip(color(second)).map(<[_; 2]>::from);
        let (world, position) = (first.world().clone(), first.position);
        // One rabbit in 20 has the coat of the place, not of a parent.
        // So does one that takes after neither parent.
        let odd = random.next_below(20) == 0 && kind.info().is_some_and(|k| k.name == "rabbit");
        if (like.is_none() || odd)
            && let Some(name) = kind.info().map(|k| k.name)
        {
            for coat in self.coat_at(&world, name, position, random.next_u64()) {
                metadata.retain(|(index, _)| *index != coat.0);
                metadata.push(coat);
            }
        }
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
        baby.parent_colors = parent_colors;
        baby.new_kid(random);
        baby.grown_to(Life::born(growth));
        self.entities.add(id, baby);
        self.raise_entity(SPAWNED, id);
    }
}
