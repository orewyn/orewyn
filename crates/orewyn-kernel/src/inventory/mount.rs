//! The screen of a mount: its saddle, its body slot and the slots of its chest
//! ([ADR-0753](../../../../docs/adr/ADR-0753-the-provider-of-mobs-says-what-a-mount-wears.md)).

use std::sync::Arc;

use orewyn_shared::world::mobs::is_horse_kin;
use orewyn_shared::world::physics::Aabb;

use super::click::Rule;
use super::container::Kind;
use super::layout::Open;
use super::vehicle::Holding;
use crate::kernel::entities::worn_slot;
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, MountWindow};
use crate::model::{EquipmentSlot, GameMode};

/// The slots before those of the chest: the saddle and the body.
const GEAR: [EquipmentSlot; 2] = [EquipmentSlot::Saddle, EquipmentSlot::Body];

/// What the client needs beside the slots to show the screen of a mount; nothing for another
/// screen.
pub(super) fn mount_window(open: &Open) -> Option<MountWindow> {
    match (open.vehicle, open.kind) {
        (Some(Holding::Mount(mob)), Kind::Mount { columns }) => Some(MountWindow {
            entity: mob.0,
            columns,
        }),
        _ => None,
    }
}

/// Whether the client has a screen for a mount of the type `kind`, without `minecraft:`.
fn has_client_screen(kind: &str) -> bool {
    is_horse_kin(kind) || kind.ends_with("nautilus")
}

impl State {
    /// The screen of the mount `mob` of `world`: none for one that is gone or dies, that the
    /// client has no screen for, or that is wild and tamed by riding.
    pub(super) fn mount_screen(&self, world: &str, mob: EntityId) -> Option<Kind> {
        let e = self.entities.all.get(&mob)?;
        let dies = e.wounds.is_dying() || e.wounds.health.is_some_and(|h| h <= 0.0);
        let shows = e.kind.info().is_some_and(|k| has_client_screen(k.name));
        if dies || !shows || e.world() != world {
            return None;
        }
        self.mount_of(mob)?;
        if self.breaks_in_wild(mob) {
            return None;
        }
        let chested = self.has_chest(mob);
        let columns = if chested { self.chest_columns(mob) } else { 0 };
        Some(Kind::Mount { columns })
    }

    /// Opens the screen of `mob` for a player by it. Returns whether it has one for them.
    pub(crate) fn open_mount_screen(&mut self, player: EntityId, mob: EntityId) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let held = Holding::Mount(mob);
        if self.mode_of(player) == GameMode::Spectator || self.vehicle_kind(&world, held).is_none()
        {
            return false;
        }
        self.open_vehicle(player, held);
        true
    }

    /// Whether the open screen still shows what `mob` has and the player still stands by it.
    pub(super) fn mount_screen_reaches(
        &self,
        player: EntityId,
        world: &str,
        mob: EntityId,
        kind: Kind,
    ) -> bool {
        let hit = self.entities.all.get(&mob).and_then(|e| {
            let (width, height) = mob_size(e)?;
            Some(Aabb::of_entity(e.position, width, height))
        });
        self.members.get(&player).is_some_and(|w| w == world)
            && self.mount_screen(world, mob) == Some(kind)
            && hit.is_some_and(|hit| self.screen_reaches(player, hit))
    }

    /// What the two gear slots of an open mount screen take; nothing for other screens.
    pub(super) fn mount_rules(&self, open: &Open) -> Option<[Rule; 2]> {
        let Some(Holding::Mount(mob)) = open.vehicle else {
            return None;
        };
        let mount = self.mount_of(mob)?;
        let saddle = mount
            .saddle
            .filter(|s| worn_slot(s) == EquipmentSlot::Saddle);
        let saddle: Arc<[String]> = saddle.into_iter().collect();
        Some([Rule::Named(saddle), Rule::Named(mount.wears.into())])
    }

    /// The slots of the screen of `mob` with `columns` of chest.
    pub(super) fn mount_screen_slots(&self, mob: EntityId, columns: u8) -> Vec<Option<ItemStack>> {
        let gear = self.entities.all.get(&mob).and_then(|e| e.gear.as_deref());
        let mut slots: Vec<_> = GEAR
            .iter()
            .map(|&slot| gear.and_then(|g| g.get(slot)).cloned())
            .collect();
        slots.resize(GEAR.len() + 3 * usize::from(columns), None);
        for (at, stack) in self.chest_items(mob) {
            if let Some(slot) = slots.get_mut(GEAR.len() + usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }

    /// Keeps what the slots of the screen of `mob` hold now. What the chest holds past them
    /// stays.
    pub(super) fn set_mount_screen_slots(&mut self, mob: EntityId, slots: &[Option<ItemStack>]) {
        let gear = slots.iter().take(GEAR.len());
        for (&slot, now) in GEAR.iter().zip(gear) {
            let e = self.entities.all.get(&mob);
            let was = e.and_then(|e| e.gear.as_deref()?.get(slot));
            if was == now.as_ref() {
                continue;
            }
            match now {
                Some(stack) => self.put_on(mob, slot, stack.clone()),
                None => self.set_gear(mob, slot, None),
            }
        }
        let chest = slots.get(GEAR.len()..).unwrap_or_default();
        if chest.is_empty() {
            return;
        }
        let mut items: Vec<_> = self.chest_items(mob);
        items.retain(|(at, _)| usize::from(*at) >= chest.len());
        items.extend(
            chest
                .iter()
                .enumerate()
                .filter_map(|(at, stack)| Some((u8::try_from(at).ok()?, stack.clone()?))),
        );
        items.sort_by_key(|(at, _)| *at);
        self.set_chest_items(mob, &items);
    }
}
