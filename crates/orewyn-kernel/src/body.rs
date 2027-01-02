//! Applies the changes of players' bodies that plugins asked for, and tells
//! plugins how the bodies are
//! ([ADR-0340](../../../docs/adr/ADR-0340-plugins-change-the-player-s-body.md)).

use crate::kernel::combat::Source;
use crate::model::{
    AttributeKind, AttributeModifier, AttributesRead, BodyChange, CombatCommand, PlayerCommand,
    SavedAttribute, Vitals, loaded_attributes, saved_attributes,
};

use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Applies one change; the dead are left as they are.
    pub(crate) fn change_body(&mut self, player: EntityId, change: BodyChange) {
        if self.deaths.is_dead(player) {
            return;
        }
        match change {
            BodyChange::Vitals {
                health,
                food,
                saturation,
                level,
                progress,
            } => {
                if level.is_some() || progress.is_some() {
                    self.set_experience(player, level, progress);
                }
                self.set_food(player, food, saturation);
                if let Some(health) = health {
                    self.set_health(player, health);
                }
            }
            BodyChange::Experience { amount, levels } => {
                let cause = ExperienceCause::Plugin;
                self.change_experience(player, amount, levels, cause);
            }
            BodyChange::AddEffect(effect, source) => {
                self.give_effect_from(player, effect, source);
            }
            BodyChange::RemoveEffect(effect) => {
                self.take_effects(player, Some(effect));
            }
            BodyChange::ClearEffects => {
                self.take_effects(player, None);
            }
            BodyChange::Attribute(name, value) => self.set_attribute_base(player, name, value),
            BodyChange::AddModifier(name, modifier) => {
                self.add_modifier(player, name, modifier);
            }
            BodyChange::RemoveModifier(name, id) => self.remove_modifier(player, name, &id),
            BodyChange::Damage(kind, amount) => self.harm(player, &kind, amount),
            BodyChange::Cooldown(group, ticks) => self.set_cooldown(player, &group, ticks),
            BodyChange::Velocity(velocity) => {
                let command = CombatCommand::Velocity(velocity);
                self.send_command(player, PlayerCommand::Combat(command));
            }
        }
    }

    pub(crate) fn set_experience(
        &mut self,
        player: EntityId,
        level: Option<u32>,
        progress: Option<f32>,
    ) {
        let experience = &mut self.inventory(player).experience;
        experience.level = level.unwrap_or(experience.level);
        experience.progress = progress.unwrap_or(experience.progress);
        self.show_experience(player);
    }

    /// Sends the bar, also an empty one.
    fn show_experience(&mut self, player: EntityId) {
        let experience = self.experience(player);
        self.send_command(player, PlayerCommand::Experience(experience));
    }

    fn set_food(&mut self, player: EntityId, food: Option<u32>, saturation: Option<f32>) {
        if food.is_none() && saturation.is_none() {
            return;
        }
        let data = &mut self.fighter(player).hunger.food;
        data.food = food.unwrap_or(data.food);
        #[expect(clippy::cast_precision_loss, reason = "food is 0 to 20")]
        let most = data.food as f32;
        data.saturation = saturation.unwrap_or(data.saturation).min(most);
        self.send_vitals(player);
    }

    fn set_health(&mut self, player: EntityId, health: f32) {
        let living = self.living(player);
        living.health = health.clamp(0.0, living.max_health());
        let died = living.is_dead();
        self.send_vitals(player);
        let data = self.player_settings.combat.as_ref();
        if let Some(kind) = data.and_then(|d| d.kind("generic_kill")).filter(|_| died) {
            self.die(player, Source::environment(kind), None);
        }
    }

    fn set_attribute_base(&mut self, player: EntityId, name: &'static str, value: Option<f64>) {
        let bases = &mut self.inventory(player).bases;
        match value {
            Some(value) => bases.insert(name, value),
            None => bases.remove(name),
        };
        // The client is told by the next sync of attributes.
        self.keep_max_health(player);
    }

    fn add_modifier(&mut self, player: EntityId, name: &'static str, modifier: AttributeModifier) {
        self.inventory(player).modifiers.add(name, modifier);
        self.keep_max_health(player);
    }

    fn remove_modifier(&mut self, player: EntityId, name: &str, id: &str) {
        self.inventory(player).modifiers.remove(name, id);
        self.keep_max_health(player);
    }

    /// Gives the living entity the maximum that plugins made, as after a respawn.
    pub(crate) fn keep_max_health(&mut self, player: EntityId) {
        let base = self.attribute_base(player, "max_health", 20.0);
        let total = self.attribute(player, "max_health", base).total();
        #[expect(clippy::cast_possible_truncation, reason = "1 to 1024")]
        let max = total.clamp(1.0, 1024.0) as f32;
        self.living(player).set_base_max_health(max);
    }

    /// What is saved of the attributes that plugins changed.
    pub(crate) fn saved_player_attributes(&self, player: EntityId) -> Vec<SavedAttribute> {
        let inventory = self.inventories.players.get(&player);
        inventory.map_or_else(Vec::new, |i| saved_attributes(&i.bases, &i.modifiers))
    }

    /// Gives a player the attributes that were saved of it. A base that is the player's
    /// own, as a vanilla file has many, is none that was set.
    pub(crate) fn restore_attributes(&mut self, player: EntityId, saved: &[SavedAttribute]) {
        let (mut bases, modifiers) = loaded_attributes(saved);
        bases.retain(|name, base| {
            AttributeKind::named(name).is_some_and(|a| a.base.to_bits() != base.to_bits())
        });
        let inventory = self.inventory(player);
        (inventory.bases, inventory.modifiers) = (bases, modifiers);
        self.keep_max_health(player);
    }

    /// The base value of an attribute: what a plugin set, or else `vanilla`.
    pub(crate) fn attribute_base(&self, player: EntityId, name: &str, vanilla: f64) -> f64 {
        let set = AttributeKind::named(name).and_then(|a| {
            let inventory = self.inventories.players.get(&player)?;
            inventory.bases.get(a.name).copied()
        });
        set.unwrap_or(vanilla)
    }

    /// The base values and modifiers of a player, for plugins that name them by UUID.
    pub(crate) fn player_attributes(&self, player: EntityId) -> AttributesRead {
        let inventory = self.inventories.players.get(&player);
        let modifiers = inventory.map(|i| i.modifiers.clone()).unwrap_or_default();
        let mut read = AttributesRead::new(modifiers, |a| {
            Some(self.attribute_base(player, a.name, a.base))
        });
        read.worn = self.player_worn(player);
        read
    }

    /// How a player's body is, for plugins to read.
    pub(crate) fn vitals_of(&self, player: EntityId) -> Vitals {
        let experience = self.experience(player);
        let inventory = self.inventories.players.get(&player);
        let mut vitals = Vitals {
            level: experience.level,
            progress: experience.progress,
            total: experience.total,
            bases: inventory.map(|i| i.bases.clone()).unwrap_or_default(),
            modifiers: inventory.map(|i| i.modifiers.clone()).unwrap_or_default(),
            ..Vitals::default()
        };
        let Some(fighter) = self.melee.fighters.get(&player) else {
            return vitals;
        };
        let living = &fighter.living;
        vitals.cooldowns = self.cooldowns_of(player);
        vitals.health = living.health.max(0.0);
        vitals.max_health = living.max_health();
        vitals.absorption = living.absorption;
        vitals.food = fighter.hunger.food.food;
        vitals.saturation = fighter.hunger.food.saturation;
        let effects = living.effects.iter();
        vitals.effects = effects
            .map(|e| (e.effect, e.amplifier, e.duration))
            .collect();
        vitals
    }
}
