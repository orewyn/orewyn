//! Name tags, and the names that mobs carry, as in vanilla 26.4.1.
//!
//! `ponytail:` an armour stand that a world holds as a placed entity takes no name. Upgrade
//! path: a change of the placed entity.

use crate::kernel::entities::{Entity, Kept};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::CustomName;
use crate::model::{GameMode, Hand, Metadata, MetadataValue, Text};

const NAME_TAG: &str = "minecraft:name_tag";
/// The metadata index of a custom name.
const NAME: u8 = 2;
/// The metadata index of whether gravity is off.
const NO_GRAVITY: u8 = 5;
/// What the clients are told of what has no gravity.
pub(super) const FLOATS: Metadata = (NO_GRAVITY, MetadataValue::Bool(true));
/// The metadata indices of a custom name, of whether it shows, and of silence and gravity.
const NAMES: std::ops::Range<u8> = 2..NO_GRAVITY + 1;

/// The name of a mob, for the one that it turns into.
pub(crate) struct Name {
    shown: Vec<Metadata>,
    stored: Option<CustomName>,
}

impl Entity {
    /// Whether gravity is off, as the clients are told.
    pub(crate) fn no_gravity(&self) -> bool {
        self.metadata.contains(&FLOATS)
    }

    /// The custom name, if it has one.
    pub(crate) fn custom_name(&self) -> Option<&Text> {
        self.metadata.iter().find_map(|m| match m {
            (NAME, MetadataValue::OptionalText(name)) => Some(name),
            _ => None,
        })
    }

    pub(crate) fn name_taken(&self) -> Name {
        let named = self.metadata.iter().filter(|(i, _)| NAMES.contains(i));
        Name {
            shown: named.cloned().collect(),
            stored: self
                .kept
                .as_deref()
                .and_then(|k| CustomName::of_entity(&k.nbt)),
        }
    }

    pub(crate) fn take_name(&mut self, name: Name) {
        self.describe(name.shown);
        if let Some(stored) = name.stored {
            self.store_name(&stored);
        }
    }

    /// Puts the name into the NBT that is saved with it, for other programs.
    fn store_name(&mut self, name: &CustomName) {
        let kept = self.kept.get_or_insert_with(|| {
            Box::new(Kept {
                nbt: Vec::new(),
                passengers: Vec::new(),
            })
        });
        if let Some(nbt) = name.on_entity(&kept.nbt) {
            kept.nbt = nbt;
        }
    }
}

impl State {
    /// Returns whether a renamed name tag in the hand names the mob `target`, which then
    /// never despawns. Creative mode keeps the tag.
    pub(super) fn name_mob(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some((slot, _)) = used.held.filter(|(_, item)| item == NAME_TAG) else {
            return false;
        };
        let tag = self.inventory(player).own.get(slot);
        let Some(name) = tag.and_then(|s| s.as_ref()?.custom_name()) else {
            return false;
        };
        let Some(only) = name.on_entity(&[]) else {
            return false;
        };
        let format = self.player_settings.items.format.as_ref();
        let mut shown = format
            .map(|f| f.appearance(used.kind, &only))
            .unwrap_or_default();
        shown.retain(|(index, _)| *index == NAME);
        let Some(entity) = self.entities.all.get_mut(&target) else {
            return false;
        };
        entity.describe(shown);
        entity.store_name(&name);
        entity.natural = None;
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, slot, NAME_TAG);
        }
        self.swing(player, hand);
        true
    }
}
