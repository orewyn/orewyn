//! What a dispenser puts on a mob: gear, as vanilla allows it, and the chest of a donkey, mule or
//! llama.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::entities::Entity;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, KEPT_CHANCE, Mount, index_of, slot_for};
use crate::model::{EquipmentSlot, SoundCategory};

pub(super) mod rules;

/// What the rules need to know of one mob.
#[derive(Clone, Copy)]
struct Wearer {
    kind: &'static str,
    baby: bool,
    tame: bool,
    picks_up: bool,
}

/// The slot that a mob wears the saddle `item` in.
pub(crate) fn worn_slot(item: &str) -> EquipmentSlot {
    rules::slot(item).unwrap_or(EquipmentSlot::Saddle)
}

impl State {
    /// Puts one of `stack` on the first mob in the block at `pos` that takes it. A mob keeps
    /// what it got: it drops whole when the mob dies, and the mob stays.
    pub(crate) fn dress_mob(&mut self, world: &str, pos: Pos, stack: &ItemStack) -> bool {
        let item = stack.kind.name.as_str();
        let slot = rules::slot(item).unwrap_or_else(|| slot_for(stack.kind.equip));
        // What is only held is never put on, but for a shield in the other hand.
        if slot == EquipmentSlot::MainHand {
            return false;
        }
        let found = self.mobs_in(world, pos).into_iter().find(|id| {
            let mob = self.entities.all.get(id);
            mob.is_some_and(|e| {
                let free = e.gear.as_ref().is_none_or(|g| g.get(slot).is_none());
                let wild = slot == EquipmentSlot::Saddle && self.breaks_in_wild(*id);
                free && !wild && self.wearer(e).is_some_and(|w| rules::takes(w, slot, item))
            })
        });
        let Some(id) = found else {
            return false;
        };
        let one = ItemStack {
            count: 1,
            ..stack.clone()
        };
        self.set_gear(id, slot, Some(one));
        let Some(e) = self.entities.all.get_mut(&id) else {
            return true;
        };
        e.gear.get_or_insert_default().chances[index_of(slot)] = KEPT_CHANCE;
        e.natural = None;
        let (at, kind) = (e.position, e.kind.info().map_or("", |k| k.name));
        let own = (slot == EquipmentSlot::Saddle).then(|| rules::saddle_sound(kind));
        if let Some(sound) = own.or(stack.kind.equip_sound.as_deref()) {
            self.sound_near(world, at, sound, SoundCategory::Neutral, (1.0, 1.0));
        }
        true
    }

    /// Puts a chest on the first tamed donkey, mule or llama in the block at `pos` that has
    /// none.
    ///
    /// `ponytail:` the chest holds nothing and none of these mobs can be hurt yet. Upgrade
    /// path: its slots, and dropping it on death, with riding horses (issue 1298).
    pub(crate) fn chest_mob(&mut self, world: &str, pos: Pos) -> bool {
        let found = self.mobs_in(world, pos).into_iter().find_map(|id| {
            let e = self.entities.all.get(&id)?;
            let kind = e.kind.info()?.name;
            let mount = self.mount(e);
            (rules::carries(kind) && rules::is_tame(kind, mount, e.tame.is_some()) && !mount.chest)
                .then_some((id, kind))
        });
        let format = self.player_settings.items.format.as_ref();
        let (Some((id, kind)), Some(format)) = (found, format) else {
            return false;
        };
        let Some(e) = self.entities.all.get_mut(&id) else {
            return false;
        };
        let kept = e.kept.get_or_insert_default();
        kept.nbt = format.with_chest(&kept.nbt);
        let looks = format.appearance(kind, &kept.nbt);
        e.describe(looks);
        e.natural = None;
        let at = e.position;
        let sound = rules::chest_sound(kind);
        self.sound_near(world, at, sound, SoundCategory::Block, (1.0, 1.0));
        true
    }

    fn mount(&self, e: &Entity) -> Mount {
        let format = self.player_settings.items.format.as_ref();
        let kept = e.kept.as_deref();
        format
            .zip(kept)
            .map(|(f, k)| f.mount(&k.nbt))
            .unwrap_or_default()
    }

    fn wearer(&self, e: &Entity) -> Option<Wearer> {
        let kind = e.kind.info()?.name;
        let mount = self.mount(e);
        Some(Wearer {
            kind,
            baby: e.life.is_baby(),
            tame: rules::is_tame(kind, mount, e.tame.is_some()),
            // A plugin's mob wears what is put on it.
            picks_up: e.body.is_some() || e.gear.as_ref().is_some_and(|g| g.picks_up),
        })
    }
}
