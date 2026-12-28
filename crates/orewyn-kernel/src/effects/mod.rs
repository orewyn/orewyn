//! The status effects of players: their ticks, and what the clients learn about them.
//! Whatever changes the effects of a player, a command or a potion, changes only the
//! player's state; once a tick the difference to what the clients know is sent
//! ([ADR-0269](../../../../docs/adr/ADR-0269-status-effects-are-synced-by-difference.md)).
//! The rules are [`crate::kernel::combat`]'s.

use std::collections::BTreeMap;

use crate::kernel::combat::{EffectAction, Living};
use crate::kernel::hunger::Exertion;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{
    AttributeKind, AttributeState, CombatCommand, Deed, Effect, EffectCommand, EffectInstance,
    EffectLook, INFINITE, PlayerCommand,
};

mod asked;
pub(crate) use asked::field_duration;
pub(crate) use attributes::modifiers as attribute_modifiers;
mod attributes;

/// Vanilla sends a running effect again this often, so a client's count stays true.
const RESEND: i32 = 600;

/// What the clients know about the effects of one player.
#[derive(Debug, Default)]
pub(crate) struct Shown {
    effects: BTreeMap<Effect, EffectInstance>,
    absorption: f32,
}

impl Shown {
    /// Whether the client has to be told about `now`.
    fn stale(&self, now: &EffectInstance) -> bool {
        let Some(known) = self.effects.get(&now.effect) else {
            return true;
        };
        let flags = |e: &EffectInstance| (e.amplifier, e.ambient, e.particles, e.icon);
        // The client counts down itself: only a jump is news.
        let jumped = if now.duration == INFINITE || known.duration == INFINITE {
            now.duration != known.duration
        } else {
            now.duration > known.duration || known.duration - now.duration > 1
        };
        let due = now.duration != known.duration && now.duration % RESEND == 0;
        flags(now) != flags(known) || jumped || due
    }
}

/// What others see of the effects.
pub(crate) fn look(living: &Living) -> EffectLook {
    let mut look = EffectLook::default();
    for e in living.effects.iter() {
        if e.particles {
            look.particles |= e.effect.bit();
        }
        if e.ambient {
            look.faint |= e.effect.bit();
        }
    }
    look.ambient = !living.effects.is_empty() && living.effects.iter().all(|e| e.ambient);
    look.invisible = living.has(Effect::Invisibility);
    look.glowing = living.has(Effect::Glowing);
    look
}

impl State {
    /// One tick of the effects of every player that lives.
    pub(crate) fn tick_status_effects(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            if self.deaths.is_dead(player) {
                continue;
            }
            // Before the tick, so that a new effect starts with its whole duration, and
            // after it, so that one that ends is gone at once.
            self.sync_effects(player);
            self.run_effects(player);
            self.sync_effects(player);
        }
    }

    fn run_effects(&mut self, player: EntityId) {
        // An effect that never ends is timed by the age of its entity.
        let age = i32::try_from(self.tick % u64::from(u32::MAX >> 1)).unwrap_or(0);
        let mut later = Vec::new();
        self.living(player)
            .tick_effects(age, &mut |living, action| match action {
                EffectAction::Heal(amount) => living.heal(amount),
                other => later.push(other),
            });
        // Hunger, which runs after this, tells the client its health and food.
        for action in later {
            match action {
                EffectAction::Magic(amount) => self.harm(player, "magic", amount),
                EffectAction::Wither(amount) => self.harm(player, "wither", amount),
                EffectAction::Exhaust(amount) => self.exhaust(player, Exertion::Effect, amount),
                // Vanilla's saturation effect eats with a modifier of 1.
                EffectAction::Feed(points) => self.saturate(player, points),
                EffectAction::Heal(_) => {}
            }
        }
    }

    /// What the saturation effect feeds, unless hunger is off.
    fn saturate(&mut self, player: EntityId, points: u32) {
        if self.cfg.parts.on(orewyn_contracts::Part::Hunger) {
            self.fighter(player).hunger.food.eat(points, 1.0);
        }
    }

    fn effects_deed(&mut self, player: EntityId) {
        let living = self.living_of(player);
        let active: Vec<_> = living
            .into_iter()
            .flat_map(|living| living.effects.iter())
            .map(|e| (e.effect.name().to_owned(), e.amplifier, e.duration))
            .collect();
        self.deed(player, || Deed::EffectsChanged(active));
    }

    /// Sends what changed about the effects of a player since the last call.
    fn sync_effects(&mut self, player: EntityId) {
        let sprinting = self.body(player).stance.sprinting;
        let (living, shown) = self.living_and_shown(player);
        let now: BTreeMap<Effect, EffectInstance> = living
            .effects
            .iter()
            .map(|e| (e.effect, e.clone()))
            .collect();
        let mut news: Vec<EffectCommand> = shown
            .effects
            .keys()
            .filter(|e| !now.contains_key(e))
            .map(|&e| EffectCommand::Hide(e))
            .collect();
        let new = now.values().filter(|e| shown.stale(e));
        news.extend(new.map(|e| EffectCommand::Show(e.clone())));
        // Vanilla tells the advancements whenever it tells the client of an effect.
        let changed_effects = !news.is_empty();
        let changed = attributes::changed(&shown.effects, &now);
        let mut states = attributes::states(living, &changed, sprinting);
        if living.absorption.to_bits() != shown.absorption.to_bits() {
            shown.absorption = living.absorption;
            news.push(EffectCommand::Absorption(living.absorption));
        }
        shown.effects = now;
        let look = look(living);
        if changed_effects {
            self.effects_deed(player);
        }
        if !states.is_empty() {
            // An update replaces all modifiers, also those of the items.
            for state in &mut states {
                if let Some(kind) = AttributeKind::named(&state.attribute) {
                    let items = self.told_attribute(player, kind);
                    state.base = items.base;
                    state.modifiers.extend(items.modifiers);
                }
            }
            news.push(EffectCommand::Attributes(states));
        }
        for command in news {
            self.send_command(
                player,
                PlayerCommand::Combat(CombatCommand::Effects(command)),
            );
        }
        if self.body(player).stance.effects != look {
            self.body(player).stance.effects = look;
            self.resend_stance(player);
        }
    }

    /// What the effects of a player add to an attribute, on top of `items`.
    pub(crate) fn with_effects(
        &mut self,
        player: EntityId,
        items: AttributeState,
    ) -> AttributeState {
        let sprinting = self.body(player).stance.sprinting;
        let Some(name) = attributes::told(&items.attribute) else {
            return items;
        };
        let states = attributes::states(self.living(player), &[name], sprinting);
        let Some(mut state) = states.into_iter().next() else {
            return items;
        };
        state.base = items.base;
        state.modifiers.extend(items.modifiers);
        state
    }

    /// The effects and yellow hearts to keep of a player; the dead keep none.
    pub(crate) fn saved_effects(&self, player: EntityId) -> (Vec<EffectInstance>, f32) {
        let living = self
            .living_of(player)
            .filter(|_| !self.deaths.is_dead(player));
        let Some(living) = living else {
            return (Vec::new(), 0.0);
        };
        (living.effects.iter().cloned().collect(), living.absorption)
    }

    /// Gives a player back what it left with.
    pub(crate) fn restore_effects(
        &mut self,
        player: EntityId,
        effects: &[EffectInstance],
        absorption: f32,
    ) {
        let living = self.living(player);
        for effect in effects {
            living.effects.add(effect.clone());
        }
        living.set_absorption(absorption);
    }

    /// The client of a player starts anew, as after a change of world: it is told again.
    pub(crate) fn show_effects_again(&mut self, player: EntityId) {
        *self.living_and_shown(player).1 = Shown::default();
        // The new client neither sprints nor wears the look: both are told anew.
        let stance = &mut self.body(player).stance;
        stance.sprinting = false;
        stance.effects = EffectLook::default();
    }

    /// Takes every effect from a player who died, as vanilla does.
    pub(crate) fn end_effects(&mut self, player: EntityId) {
        let living = self.living(player);
        let active: Vec<Effect> = living.effects.iter().map(|e| e.effect).collect();
        for effect in active {
            living.remove_effect(effect);
        }
        self.sync_effects(player);
    }
}
