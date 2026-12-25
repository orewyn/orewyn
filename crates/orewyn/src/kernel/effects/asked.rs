//! `orewyn:player/effect-change`: a plugin that watches it hears and decides a change before
//! it happens
//! ([ADR i0961](../../../../../docs/adr/i0961-effect-changes-wait-for-plugins.md)). What no
//! plugin watches happens at once.

use crate::model::{Effect, EffectChange, EffectInstance, INFINITE};

use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, Datum, EffectCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(crate) const CHANGE: &str = "orewyn:player/effect-change";

impl State {
    /// Gives a player an effect, or asks the plugins first. Says whether that changes
    /// anything, as far as is known before they decide.
    pub(crate) fn give_effect_to(&mut self, player: EntityId, effect: EffectInstance) -> bool {
        self.change_effect(player, EffectChange::Give(effect))
    }

    /// Takes one effect of a player, or all of them with `None`, also those that wait.
    pub(crate) fn take_effects(&mut self, player: EntityId, only: Option<Effect>) -> bool {
        let mut active: Vec<Effect> = self
            .living(player)
            .effects
            .iter()
            .map(|e| e.effect)
            .collect();
        for (who, change) in &self.melee.effect_changes {
            if let EffectChange::Give(new) = change
                && *who == player
                && !active.contains(&new.effect)
            {
                active.push(new.effect);
            }
        }
        active.retain(|&e| only.is_none_or(|o| o == e));
        for &effect in &active {
            self.change_effect(player, EffectChange::Take(effect));
        }
        !active.is_empty()
    }

    pub(crate) fn change_effect(&mut self, player: EntityId, change: EffectChange) -> bool {
        if self.deaths.is_dead(player) {
            return false;
        }
        if !self.watched(CHANGE) {
            return self.living(player).change_effects(change);
        }
        // A weaker but longer effect changes nothing now and is still kept, so every give
        // is asked about.
        let changes = match &change {
            EffectChange::Give(new) => self.living(player).effects.clone().add(new.clone()),
            EffectChange::Take(_) => true,
        };
        self.melee.effect_changes.push((player, change));
        changes
    }

    /// The events of the changes held back since the last raise, in that order.
    pub(crate) fn effect_events(&mut self) -> Vec<New> {
        let held = std::mem::take(&mut self.melee.effect_changes);
        let mut events = Vec::with_capacity(held.len());
        for (index, (player, change)) in held.iter().enumerate() {
            let player = *player;
            // Who left since gets no event, and no handle again.
            let Some(world) = self.members.get(&player).cloned() else {
                continue;
            };
            // What a removal takes is told as the player has it, or is about to get it.
            let had = match change {
                EffectChange::Give(_) => None,
                EffectChange::Take(effect) => held[..index]
                    .iter()
                    .rev()
                    .find_map(|(who, c)| match c {
                        EffectChange::Give(new) if *who == player && new.effect == *effect => {
                            Some(new.clone())
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        let mut all = self.living_of(player)?.effects.iter();
                        all.find(|e| e.effect == *effect).cloned()
                    }),
            };
            events.push(New {
                event: CHANGE.to_owned(),
                world,
                region: self.parts.region_of(player).map(|(_, k)| *k),
                body: Body::Effect(EffectCall {
                    player: self.handles.ensure(player),
                    change: change.clone(),
                    had,
                }),
                reply: None,
            });
        }
        events
    }

    /// Does a change that nothing cancelled, with the level and time that the plugins
    /// settled on.
    pub(crate) fn apply_effect_change(
        &mut self,
        world: &str,
        call: &EffectCall,
        res: &Resolution,
    ) -> Applied {
        let player = self.handles.resolve(call.player);
        let here = player.filter(|p| {
            self.members.get(p).is_some_and(|w| w == world) && !self.deaths.is_dead(*p)
        });
        let Some(player) = here else {
            return Applied::Refused("the player left the world or died".to_owned());
        };
        match &call.change {
            EffectChange::Give(new) => {
                let mut new = new.clone();
                decide(&mut new, res);
                if new.duration == 0 {
                    return Applied::Refused("the effect has no time left".to_owned());
                }
                // Kept also when a stronger one hides it for now.
                self.living(player).add_effect(new);
                Applied::Ok(Vec::new())
            }
            EffectChange::Take(effect) => {
                if self.living(player).remove_effect(*effect) {
                    Applied::Ok(Vec::new())
                } else {
                    Applied::Refused("the player has no such effect".to_owned())
                }
            }
        }
    }
}

/// The time of an effect as the event's field counts it: one that never ends is the
/// longest, so that a plugin that changes the time cannot shorten it by accident.
pub(crate) fn field_duration(duration: i32) -> i64 {
    i64::from(if duration == INFINITE {
        i32::MAX
    } else {
        duration
    })
}

/// Puts the decided level and time into the effect.
fn decide(effect: &mut EffectInstance, res: &Resolution) {
    for field in &res.fields {
        let Some(&Datum::Int(value)) = field.values.first() else {
            continue;
        };
        match field.field.as_str() {
            // The field's bounds keep both in range.
            "amplifier" => effect.amplifier = u8::try_from(value).unwrap_or(effect.amplifier),
            "duration" if value == i64::from(i32::MAX) => effect.duration = INFINITE,
            "duration" => effect.duration = i32::try_from(value).unwrap_or(effect.duration),
            _ => {}
        }
    }
}
