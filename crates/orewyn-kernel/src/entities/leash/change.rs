//! One change of who holds a leash, which plugins may refuse: `orewyn:player/leash-entity` and
//! `unleash-entity` ([ADR-0581](../../../../../docs/adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

use orewyn_shared::world::behaviour::Pos;

use super::LEAD;
use crate::kernel::entity_acts::{Asking, Intent};
use crate::kernel::events::wire::{EntityAct, HitTarget, LEASH, UNLEASH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, SoundCategory};

/// Who holds a leash after a change.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Tie {
    /// The player who acts.
    Player,
    /// A knot on the fence at this block, which is made if there is none.
    Fence(Pos),
    /// A mob or a boat.
    Entity(EntityId),
}

/// One change of a leash that a player makes.
#[derive(Debug, Clone)]
pub(crate) struct Leashing {
    pub mob: EntityId,
    /// Who holds it before.
    pub from: Option<EntityId>,
    /// Who holds it after; `None` takes it off.
    pub to: Option<Tie>,
    /// The slot of a lead that the change spends.
    pub lead: Option<usize>,
    /// The slot of the shears that cut it.
    pub shears: Option<usize>,
    /// Whether the old lead drops.
    pub drops: bool,
    /// The sound at the mob; `None` where one sound speaks for several changes.
    pub sound: Option<&'static str>,
}

/// What became of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moved {
    Now,
    /// It waits for the plugins.
    Held,
    /// It could not be done.
    No,
}

impl State {
    /// Makes a change of a leash, or holds it back for the plugins.
    pub(crate) fn leash(&mut self, player: EntityId, change: &Leashing) -> Moved {
        let event = if change.to.is_some() { LEASH } else { UNLEASH };
        let held = change.clone();
        let asked = self.ask_plugins(event, |st| st.asking_leash(player, held));
        if asked.is_none() {
            return Moved::Held;
        }
        match self.apply_leash(player, change) {
            Ok(()) => Moved::Now,
            Err(_) => Moved::No,
        }
    }

    fn asking_leash(&mut self, player: EntityId, mut change: Leashing) -> Option<Asking> {
        let world = self.members.get(&player)?.clone();
        let HitTarget::Entity(target) = self.target_in(&world, change.mob.0)? else {
            return None;
        };
        let handle = self.handles.ensure(player);
        let act = match change.to {
            None => EntityAct::Unleash {
                player: handle,
                target,
            },
            Some(to) => EntityAct::Leash {
                player: handle,
                target,
                fence: match to {
                    Tie::Fence(pos) => Some(pos),
                    Tie::Player | Tie::Entity(_) => None,
                },
                holder: match to {
                    Tie::Entity(id) => match self.target_in(&world, id.0)? {
                        HitTarget::Entity(holder) => Some(holder),
                        HitTarget::Player(_) => None,
                    },
                    Tie::Player | Tie::Fence(_) => None,
                },
            },
        };
        // A sound that spoke for several changes now speaks for this one.
        change.sound.get_or_insert("tied");
        Some(Asking {
            player: Some(player),
            world,
            act,
            intent: Intent::Leash(change),
            loot: Vec::new(),
        })
    }

    /// Changes who holds a leash, if it is still held as it was.
    pub(crate) fn apply_leash(
        &mut self,
        player: EntityId,
        change: &Leashing,
    ) -> Result<(), &'static str> {
        let tether = self.tether(change.mob).filter(|t| t.holder == change.from);
        let tether = tether.ok_or("the leash changed")?;
        let (world, position) = (tether.world.into_owned(), tether.position);
        if self.members.get(&player) != Some(&world) {
            return Err("the mob is in another world");
        }
        if let Some(slot) = change.lead {
            let held = self
                .inventory(player)
                .own
                .get(slot)
                .and_then(Option::as_ref);
            if held.is_none_or(|s| s.kind.name != LEAD) {
                return Err("the lead is gone");
            }
        }
        let holder = self.new_holder(player, &world, change)?;
        if change.drops {
            self.drop_lead(change.mob);
        }
        self.set_leash(change.mob, holder);
        if let Some(slot) = change.lead {
            self.used(player, LEAD);
            if self.mode_of(player) != GameMode::Creative {
                self.use_up(player, slot, LEAD);
            }
        }
        if let Some(slot) = change.shears {
            self.wear_used(player, slot, 1);
        }
        self.drop_empty_knot(change.from);
        match change.sound {
            Some("snip") => {
                let category = SoundCategory::Player;
                self.sound_near(&world, position, "item.shears.snip", category, (1.0, 1.0));
            }
            Some(what) => self.lead_sound(&world, position, what),
            None => {}
        }
        Ok(())
    }

    /// The holder that a change names, with a knot made for a fence that has none.
    fn new_holder(
        &mut self,
        player: EntityId,
        world: &str,
        change: &Leashing,
    ) -> Result<Option<EntityId>, &'static str> {
        let (holder, made) = match change.to {
            None => return Ok(None),
            Some(Tie::Player) => (player, false),
            Some(Tie::Entity(holder)) => (holder, false),
            Some(Tie::Fence(pos)) => {
                if !self.is_fence(world, pos) {
                    return Err("there is no fence");
                }
                match self.knot_at(world, pos) {
                    Some(knot) => (knot, false),
                    None => (self.tie_knot(world, pos).ok_or("no knot")?, true),
                }
            }
        };
        let (snap, _) = self.leash_limits(change.mob);
        if self
            .leash_length(change.mob, holder)
            .is_none_or(|d| d > snap)
        {
            if made {
                self.remove_knot(holder);
            }
            return Err("it is too far away");
        }
        Ok(Some(holder))
    }

    fn drop_empty_knot(&mut self, holder: Option<EntityId>) {
        let knot = holder.filter(|h| self.entities.knots.contains(h));
        if let Some(knot) = knot.filter(|&k| self.led_by(k).is_empty()) {
            self.remove_knot(knot);
        }
    }

    pub(super) fn remove_knot(&mut self, knot: EntityId) {
        self.entities.knots.remove(&knot);
        self.remove_entity(knot);
    }
}
