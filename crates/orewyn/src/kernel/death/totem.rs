//! The totem of undying: a player who holds one does not die of a blow.

use crate::model::{CombatCommand, Deed, DeedItem, Effect, EffectInstance, Hand, PlayerCommand};

use crate::kernel::combat::{DamageKind, DamageTag};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;

/// ponytail: the one item that vanilla gives `death_protection`, with its effects. Upgrade
/// path: read the component of the held stack, for items that commands and plugins give it.
const TOTEM: &str = "minecraft:totem_of_undying";

/// Its effects, amplifiers and ticks.
const EFFECTS: [(Effect, u8, i32); 3] = [
    (Effect::Regeneration, 1, 900),
    (Effect::Absorption, 1, 100),
    (Effect::FireResistance, 0, 800),
];

/// Vanilla's entity event of the totem's animation and sound.
const ANIMATION: i8 = 35;

impl State {
    /// Takes a totem from a hand of a player with no health left, and keeps it alive. Says
    /// whether it did: nothing protects from what bypasses invulnerability, such as the
    /// void.
    pub(crate) fn use_totem(&mut self, player: EntityId, kind: DamageKind) -> bool {
        let data = self.player_settings.combat.as_ref();
        if data.is_none_or(|d| d.is(kind, DamageTag::BypassesInvulnerability)) {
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
        self.count(player, StatType::Used, TOTEM, 1);
        self.deed(player, || {
            Deed::UsedTotem(DeedItem {
                name: TOTEM.to_owned(),
                count: 1,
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
