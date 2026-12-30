//! The totem of undying: a player who holds one does not die of a blow, and nor does a mob
//! that can be hurt.

use crate::model::{CombatCommand, Deed, DeedItem, Effect, EffectInstance, Hand, PlayerCommand};

use crate::kernel::combat::{DamageKind, DamageTag};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// ponytail: the one item that vanilla gives `death_protection`, with its effects. Upgrade
/// path: read the component of the held stack, for items that commands and plugins give it.
pub(crate) const TOTEM: &str = "minecraft:totem_of_undying";

/// Its effects, amplifiers and ticks.
pub(crate) const EFFECTS: [(Effect, u8, i32); 3] = [
    (Effect::Regeneration, 1, 900),
    (Effect::Absorption, 1, 100),
    (Effect::FireResistance, 0, 800),
];

/// Vanilla's entity event of the totem's animation and sound.
pub(crate) const ANIMATION: i8 = 35;

impl State {
    /// Whether a totem protects from damage of this kind: nothing protects from what
    /// bypasses invulnerability, such as the void.
    pub(crate) fn totem_protects(&self, kind: DamageKind) -> bool {
        let data = self.player_settings.combat.as_ref();
        data.is_some_and(|d| !d.is(kind, DamageTag::BypassesInvulnerability))
    }

    /// Takes a totem from a hand of a player with no health left, and keeps it alive. Says
    /// whether it did.
    pub(crate) fn use_totem(&mut self, player: EntityId, kind: DamageKind) -> bool {
        if !self.totem_protects(kind) {
            return false;
        }
        let inventory = self.inventory(player);
        let slot = inventory.selected;
        let holds = |&hand: &Hand| {
            let held = inventory.in_hand(hand, slot);
            held.is_some_and(|s| s.kind.name == TOTEM)
        };
        let Some(hand) = [Hand::Main, Hand::Off].into_iter().find(holds) else {
            return false;
        };
        inventory.use_one_of(hand, slot);
        self.show_window(player);
        self.used(player, TOTEM);
        self.deed(player, || {
            Deed::UsedTotem(DeedItem {
                name: TOTEM.to_owned(),
                count: 1,
                ..DeedItem::default()
            })
        });
        self.living(player).health = 1.0;
        self.take_effects(player, None);
        for (effect, amplifier, ticks) in EFFECTS {
            self.give_effect_to(player, EffectInstance::new(effect, amplifier, ticks));
        }
        self.send_command(
            player,
            PlayerCommand::Combat(CombatCommand::Totem(ANIMATION)),
        );
        if let Some(world) = self.members.get(&player).cloned() {
            self.tracking.status(world, player, ANIMATION);
        }
        true
    }
}
