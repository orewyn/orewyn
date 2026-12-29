//! The boats, carts and end crystals that an explosion would harm, which plugins may keep:
//! `orewyn:world/break-entity`
//! ([ADR-3137](../../../../docs/adr/ADR-3137-plugins-keep-vehicles-and-crystals-from-explosions.md)).

use crate::kernel::entity_acts::{Asking, Intent};
use crate::kernel::events::wire::{BREAK_ENTITY, BreakCause, BreakLoss, EntityAct};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;

/// What an explosion reaches, with what it does to it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Blasted {
    /// A boat by its number.
    Boat(u64, Harm),
    /// A minecart by its number.
    Cart(u64, Harm),
    /// An end crystal by its UUID.
    Crystal([u8; 16]),
}

impl State {
    /// Does the harm of an explosion that `by` caused, or holds it back for the plugins. The
    /// push of the explosion is no harm, and is never held back.
    pub(super) fn blast_harm(&mut self, world: &str, mut what: Blasted, by: Option<EntityId>) {
        if self.watched(BREAK_ENTITY) {
            self.push_ahead(world, &mut what);
        }
        let asked = self.ask_plugins(BREAK_ENTITY, |st| st.asking_blasted(world, what, by));
        if asked.is_some() {
            // What is gone by now takes no harm.
            let _ = self.apply_blasted(world, what);
        }
    }

    /// Pushes the vehicle at once, and takes the push out of the harm.
    fn push_ahead(&mut self, world: &str, what: &mut Blasted) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        match what {
            Blasted::Boat(number, harm) => {
                chunks.push_boat(*number, std::mem::take(&mut harm.push));
            }
            Blasted::Cart(number, harm) => {
                chunks.push_cart(*number, std::mem::take(&mut harm.push));
            }
            Blasted::Crystal(_) => {}
        }
    }

    fn asking_blasted(
        &mut self,
        world: &str,
        what: Blasted,
        by: Option<EntityId>,
    ) -> Option<Asking> {
        let target = match what {
            Blasted::Boat(number, _) => self.boat_entity(world, number)?,
            Blasted::Cart(number, _) => self.cart_entity(world, number)?,
            Blasted::Crystal(uuid) => {
                let id = self.placed_number(world, uuid)?;
                self.placed_target(world, id)?
            }
        };
        let by = by.filter(|p| self.members.contains_key(p));
        let act = EntityAct::BreakEntity {
            target,
            cause: BreakCause::Explosion,
            loss: BreakLoss::All,
            player: by.map(|p| self.handles.ensure(p)),
        };
        Some(Asking {
            player: None,
            world: world.to_owned(),
            act,
            intent: Intent::Blast(what),
            loot: Vec::new(),
        })
    }

    /// Harms what nothing kept, if it is still there.
    pub(crate) fn apply_blasted(&mut self, world: &str, what: Blasted) -> Result<(), &'static str> {
        const GONE: &str = "it is gone";
        let chunks = self.chunks.get(world).ok_or(GONE)?;
        match what {
            Blasted::Boat(number, harm) => {
                chunks.boats.get(number).ok_or(GONE)?;
                self.damage_boat(world, number, harm);
            }
            Blasted::Cart(number, harm) => {
                chunks.carts.get(number).ok_or(GONE)?;
                self.damage_cart(world, number, harm);
            }
            Blasted::Crystal(uuid) => {
                let crystal = self.crystals(world).find(|c| c.uuid == uuid).ok_or(GONE)?;
                self.remove_crystal(world, &crystal);
            }
        }
        Ok(())
    }
}
