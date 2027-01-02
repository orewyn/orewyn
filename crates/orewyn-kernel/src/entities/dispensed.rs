//! What a dispenser puts on a mob: gear, as vanilla allows it, and the chest of a donkey, mule or
//! llama.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::mobs::NativeMobs;

use crate::kernel::entities::Entity;
use crate::kernel::riding::grown_mount;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::{ContainerFormat, ItemStack, Mount, slot_for};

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

/// Whether `e` takes a chest and has none: a mount whose provider `mobs` says so, else a
/// tamed donkey, mule or llama.
pub(crate) fn takes_chest(
    e: &Entity,
    mobs: Option<&dyn NativeMobs>,
    format: Option<&dyn ContainerFormat>,
) -> bool {
    let Some(format) = format else {
        return false;
    };
    let said = e.kept.as_deref().map(|k| format.mount(&k.nbt));
    let said = said.unwrap_or_default();
    if said.chest {
        return false;
    }
    if let Some(mount) = grown_mount(e, mobs).filter(|_| !e.life.is_baby()) {
        // A wild one that is tamed by riding takes nothing.
        return mount.chest > 0 && !(mount.breaks_in && e.tame.is_none());
    }
    let kind = e.kind.info().map_or("", |k| k.name);
    rules::carries(kind) && rules::is_tame(kind, said, e.tame.is_some())
}

impl State {
    /// Puts one of `stack` on the first mob in the block at `pos` that takes it. A mob keeps
    /// what it got: it drops whole when the mob dies, and the mob stays.
    pub(crate) fn dress_mob(&mut self, world: &str, pos: Pos, stack: &ItemStack) -> bool {
        let found = self.mobs_in(world, pos).into_iter().find_map(|id| {
            let slot = self.slot_on(id, stack)?;
            let gear = self.entities.all.get(&id)?.gear.as_ref();
            gear.is_none_or(|g| g.get(slot).is_none())
                .then_some((id, slot))
        });
        let Some((id, slot)) = found else {
            return false;
        };
        let one = ItemStack {
            count: 1,
            ..stack.clone()
        };
        self.put_on(id, slot, one);
        self.show_mount_viewers(id);
        true
    }

    /// The slot that `mob` takes `stack` into from a dispenser: what its provider says of a
    /// mount, else what vanilla says.
    fn slot_on(&self, mob: EntityId, stack: &ItemStack) -> Option<EquipmentSlot> {
        let item = stack.kind.name.as_str();
        if let Some(slot) = self.mount_slot(mob, item) {
            return Some(slot);
        }
        let slot = rules::slot(item).unwrap_or_else(|| slot_for(stack.kind.equip));
        let animal = matches!(slot, EquipmentSlot::Body | EquipmentSlot::Saddle);
        // What is only held is never put on, but for a shield in the other hand.
        if slot == EquipmentSlot::MainHand || (animal && self.mount_of(mob).is_some()) {
            return None;
        }
        let e = self.entities.all.get(&mob)?;
        let takes = self.wearer(e).is_some_and(|w| rules::takes(w, slot, item));
        takes.then_some(slot)
    }

    /// Puts a chest on the first mob in the block at `pos` that [`takes_chest`].
    pub(crate) fn chest_mob(&mut self, world: &str, pos: Pos) -> bool {
        let mobs = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.as_deref());
        let format = self.player_settings.items.format.as_deref();
        let found = self.mobs_in(world, pos).into_iter().find(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| takes_chest(e, mobs, format))
        });
        found.is_some_and(|id| self.add_chest(id))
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
