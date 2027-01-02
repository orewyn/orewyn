//! What a plugin learns of a dying player or mob, and how it saves one
//! ([ADR-3379](../../../../docs/adr/ADR-3379-plugins-save-the-dying.md)).

use crate::kernel::combat::{DamageKind, DamageTag};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Datum, Doomed};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{CombatCommand, Deed, DeedItem, EquipmentSlot, PlayerCommand};

/// Vanilla's entity event of the totem's animation and sound.
const TOTEM_ANIMATION: i8 = 35;

/// What the plugins decided for one that they keep alive.
#[derive(Debug, Default)]
pub(crate) struct Saving {
    /// The health that is left; full health without it.
    pub health: Option<f32>,
    /// The item of the totem animation.
    pub totem: Option<String>,
}

impl Saving {
    pub(crate) fn of(res: &Resolution) -> Self {
        let value = |name: &str| {
            let field = res.fields.iter().find(|f| f.field == name);
            field.and_then(|f| f.values.first())
        };
        #[expect(clippy::cast_precision_loss, reason = "bounded game numbers")]
        let health = match value("health") {
            Some(Datum::Int(milli)) => Some(*milli as f32 / 1000.0),
            _ => None,
        };
        let totem = match value("totem") {
            Some(Datum::Str(item)) => Some(item.clone()),
            _ => None,
        };
        Self { health, totem }
    }
}

impl State {
    /// What the death event of a player or mob tells of it.
    pub(crate) fn doomed(&mut self, id: EntityId, kind: DamageKind) -> Doomed {
        let data = self.player_settings.combat.as_ref();
        let bypasses = data.is_some_and(|d| d.is(kind, DamageTag::BypassesInvulnerability));
        let [main_hand, off_hand] = [EquipmentSlot::MainHand, EquipmentSlot::OffHand].map(|slot| {
            let stack = if self.members.contains_key(&id) {
                self.inventory(id).shown(slot).cloned()
            } else {
                let gear = self.entities.all.get(&id).and_then(|e| e.gear.as_deref());
                gear.and_then(|g| g.get(slot)).cloned()
            };
            stack.map(|s| s.kind.name.clone())
        });
        Doomed {
            bypasses_invulnerability: bypasses,
            main_hand,
            off_hand,
        }
    }

    /// Has the client of the player `id` play the totem animation with `item`, which its
    /// held slot shows meanwhile.
    pub(crate) fn send_totem(&mut self, id: EntityId, item: String) {
        let inventory = self.inventory(id);
        let slot = inventory.selected;
        let held = inventory.held().cloned().map(Box::new);
        let shown = CombatCommand::TotemOf { slot, item, held };
        self.send_command(id, PlayerCommand::Combat(shown));
    }

    /// Shows the totem animation of `item` on a player or mob. Only the player that is
    /// saved sees the item; the others see the particles and hear it. An unknown item
    /// shows nothing.
    pub(crate) fn show_totem(&mut self, id: EntityId, item: &str) {
        let table = &self.player_settings.items.table;
        let Some(item) = table.get(item).and_then(|k| ItemStack::new(k, 1)) else {
            return;
        };
        let world = if let Some(world) = self.members.get(&id).cloned() {
            self.send_totem(id, item.kind.name.clone());
            // Vanilla's trigger of a used totem, which looks at the item itself.
            self.deed(id, || {
                Deed::UsedTotem(DeedItem {
                    name: item.kind.name.clone(),
                    count: 1,
                    ..DeedItem::default()
                })
            });
            world
        } else if let Some(e) = self.entities.all.get(&id) {
            e.world().clone()
        } else {
            return;
        };
        // The player's own client was told above; this is for the others.
        self.tracking.status(world, id, TOTEM_ANIMATION);
    }
}
