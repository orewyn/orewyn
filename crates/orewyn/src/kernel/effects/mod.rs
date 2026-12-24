//! The status effects of players: their ticks, and what the clients learn about them.
//! Whatever changes the effects of a player, a command or a potion, changes only the
//! player's state; once a tick the difference to what the clients know is sent
//! ([ADR i0199](../../../../docs/adr/i0199-status-effects-are-synced-by-difference.md)).
//! The rules are [`crate::kernel::combat`]'s.

use std::collections::BTreeMap;

use crate::kernel::combat::{EffectAction, Living};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{
    CombatCommand, Effect, EffectCommand, EffectInstance, EffectLook, INFINITE, PlayerCommand,
};

mod attributes;

/// Vanilla sends a running effect again this often, so a client's count stays true.
const RESEND: i32 = 600;

/// What the clients know about the effects of one player.
#[derive(Debug)]
pub(crate) struct Shown {
    effects: BTreeMap<Effect, EffectInstance>,
    absorption: f32,
    max_health: f32,
}

impl Shown {
    pub(crate) fn new(living: &Living) -> Self {
        Self {
            effects: BTreeMap::new(),
            absorption: 0.0,
            max_health: living.base_max_health,
        }
    }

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
fn look(living: &Living) -> EffectLook {
    let mut look = EffectLook::default();
    for e in living.effects.iter() {
        if e.particles {
            look.particles |= e.effect.bit();
        }
        if e.ambient {
            look.faint |= e.effect.bit();
        }
    }
    look.ambient =
        living.effects.iter().next().is_some() && living.effects.iter().all(|e| e.ambient);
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
        let living = self.living(player);
        let health = living.health;
        let mut later = Vec::new();
        living.tick_effects(age, &mut |living, action| match action {
            EffectAction::Heal(amount) => living.heal(amount),
            other => later.push(other),
        });
        if living.health > health {
            self.send_health(player);
        }
        for action in later {
            match action {
                EffectAction::Magic(amount) => self.harm(player, "magic", amount),
                EffectAction::Wither(amount) => self.harm(player, "wither", amount),
                // ponytail: nothing keeps food yet. Upgrade path: issue 198.
                EffectAction::Exhaust(_) | EffectAction::Feed(_) | EffectAction::Heal(_) => {}
            }
        }
    }

    fn send_health(&mut self, player: EntityId) {
        let health = CombatCommand::Health(self.health_of(player));
        self.send_command(player, PlayerCommand::Combat(health));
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
        let changed = attributes::changed(&shown.effects, &now);
        if !changed.is_empty() {
            let states = attributes::states(living, &changed, sprinting);
            news.push(EffectCommand::Attributes(states));
        }
        if living.absorption.to_bits() != shown.absorption.to_bits() {
            shown.absorption = living.absorption;
            news.push(EffectCommand::Absorption(living.absorption));
        }
        let max_health = living.max_health();
        let resized = max_health.to_bits() != shown.max_health.to_bits();
        shown.max_health = max_health;
        shown.effects = now;
        let look = look(living);
        for command in news {
            self.send_command(
                player,
                PlayerCommand::Combat(CombatCommand::Effects(command)),
            );
        }
        if resized {
            self.send_health(player);
        }
        if self.body(player).stance.effects != look {
            self.body(player).stance.effects = look;
            self.resend_stance(player);
        }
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
        let (living, shown) = self.living_and_shown(player);
        *shown = Shown::new(living);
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
