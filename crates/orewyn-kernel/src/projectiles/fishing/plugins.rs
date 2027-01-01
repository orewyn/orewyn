//! What plugins decide about a line: `orewyn:player/fish`, and `orewyn:world/projectile-hit`
//! for a bobber that hooks an entity
//! ([ADR-0581](../../../../../docs/adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

use super::{Bobber, Phase};
use crate::kernel::entity_acts::{Asking, Decided, FISH, Intent, PROJECTILE_HIT, totals};
use crate::kernel::events::wire::{EntityAct, FishState, HitTarget, Impact};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;
use crate::model::item::ItemStack;

/// The step of a line that waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pending {
    Reel,
    Hook(EntityId),
}

/// What a fish event says beside its state.
#[derive(Default)]
struct Line {
    catch: Vec<ItemStack>,
    experience: u32,
    hooked: Option<EntityId>,
}

impl State {
    fn asking_fish(
        &mut self,
        player: EntityId,
        state: FishState,
        intent: Intent,
        line: Line,
    ) -> Option<Asking> {
        let world = self.members.get(&player)?.clone();
        let hooked = line.hooked.and_then(|t| self.target_in(&world, t.0));
        let act = EntityAct::Fish {
            player: self.handles.ensure(player),
            state,
            catch: totals(&line.catch),
            experience: line.experience,
            hooked,
        };
        Some(Asking {
            player: Some(player),
            world,
            act,
            intent,
            loot: line.catch,
        })
    }

    /// Whether the line is cast now.
    pub(super) fn ask_cast(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
        look: [f32; 2],
    ) -> bool {
        let asked = self.ask_plugins(FISH, |st| {
            let held = st.held_as(player, hand, hotbar);
            let intent = Intent::Cast { held, look };
            st.asking_fish(player, FishState::Cast, intent, Line::default())
        });
        asked.is_some()
    }

    /// Asks about a reel. `None` while it waits.
    pub(super) fn ask_reel(
        &mut self,
        player: EntityId,
        (hand, hotbar): (Hand, u8),
    ) -> Option<Decided> {
        let bobber = self.projectiles.bobbers.get(&player)?;
        // A reel that waits is the only one.
        if bobber.pending == Some(Pending::Reel) {
            return None;
        }
        self.ask_plugins(FISH, |st| {
            let mut bobber = st.projectiles.bobbers.get(&player)?.clone();
            st.entities.all.get(&bobber.entity)?;
            let mut line = Line::default();
            match bobber.phase {
                Phase::Hooked(target) => line.hooked = Some(target),
                _ if bobber.baited.is_some() => {
                    if let Some(baited) = &bobber.baited {
                        line.catch.clone_from(&baited.catch);
                        line.experience = baited.experience;
                    }
                }
                _ => {}
            }
            bobber.pending = Some(Pending::Reel);
            st.projectiles.bobbers.insert(player, bobber);
            let held = st.held_as(player, hand, hotbar);
            let intent = Intent::Reel { held };
            st.asking_fish(player, FishState::ReelIn, intent, line)
        })
    }

    pub(super) fn end_bite(&mut self, bobber: &mut Bobber) {
        bobber.baited = None;
        self.show_biting(bobber, false);
    }

    /// Whether the bobber hooks `target` now.
    pub(super) fn ask_hook(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        target: EntityId,
    ) -> bool {
        let line = bobber.entity;
        let asked = self.ask_plugins(PROJECTILE_HIT, |st| {
            let projectile = st.spawned_target(world, line)?;
            let met: HitTarget = st
                .target_in(world, target.0)
                .or_else(|| st.faller_target(world, target))?;
            let act = EntityAct::ProjectileHit {
                projectile,
                shooter: Some(st.handles.ensure(player)),
                impact: Impact::Entity(met),
            };
            Some(Asking {
                player: Some(player),
                world: world.to_owned(),
                act,
                intent: Intent::Hook,
                loot: Vec::new(),
            })
        });
        if asked.is_none() {
            bobber.pending = Some(Pending::Hook(target));
        }
        asked.is_some()
    }

    pub(crate) fn has_line(&self, player: EntityId) -> bool {
        self.projectiles.bobbers.contains_key(&player)
    }
}
