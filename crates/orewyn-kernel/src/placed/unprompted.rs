//! A frame, a painting or an armour stand that breaks with no online player behind it, which plugins may
//! refuse: `orewyn:world/break-entity`
//! ([ADR-3136](../../../../docs/adr/ADR-3136-plugins-keep-hanging-entities-that-no-player-breaks.md)).

use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::{Change, breakable};
use crate::kernel::entity_acts::{Asking, Intent};
use crate::kernel::events::wire::{BREAK_ENTITY, BreakCause, BreakLoss, EntityAct};
use crate::kernel::tick::State;

/// What is about to break such an entity.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unprompted {
    pub uuid: [u8; 16],
    /// [`Change::Knock`], [`Change::Shot`] or [`Change::Destroy`].
    pub change: Change,
    pub cause: BreakCause,
    /// A mob does it.
    pub mob: bool,
}

impl State {
    /// Breaks it, or holds that back for the plugins.
    pub(crate) fn break_unprompted(&mut self, world: &str, placed: &SavedPlaced, by: Unprompted) {
        let asked = self.ask_plugins(BREAK_ENTITY, |st| st.asking_unprompted(world, by));
        if asked.is_some() {
            // A frame whose item cannot be read keeps it.
            let _ = self.lose(world, placed.clone(), by.change);
        }
    }

    fn asking_unprompted(&mut self, world: &str, by: Unprompted) -> Option<Asking> {
        let target = self.placed_number(world, by.uuid)?;
        let act = EntityAct::BreakEntity {
            target: self.placed_target(world, target)?,
            cause: by.cause,
            loss: match by.change {
                Change::Knock => BreakLoss::Item,
                _ => BreakLoss::All,
            },
            player: None,
        };
        Some(Asking {
            player: None,
            world: world.to_owned(),
            act,
            intent: Intent::Break(by),
            loot: Vec::new(),
        })
    }

    /// Breaks what nothing kept, as long as its cause still would.
    pub(crate) fn apply_unprompted(
        &mut self,
        world: &str,
        by: Unprompted,
    ) -> Result<(), &'static str> {
        let placed = self.placed_by_uuid(world, by.uuid).ok_or("it is gone")?;
        let spared = match by.cause {
            BreakCause::Support => self.still_hangs(world, &placed),
            BreakCause::Explosion | BreakCause::Projectile => {
                let gone =
                    matches!(&placed.body, PlacedBody::Stand(s) if !breakable(&placed, s, false));
                gone || !self.may_harm_hanging(world, &placed, None, by.mob)
            }
        };
        if spared {
            return Err("it changed");
        }
        self.lose(world, placed, by.change)
    }

    fn lose(
        &mut self,
        world: &str,
        placed: SavedPlaced,
        change: Change,
    ) -> Result<(), &'static str> {
        match (change, &placed.body) {
            (Change::Knock, PlacedBody::Frame(frame)) => {
                let frame = frame.clone();
                self.knock_out(world, placed, frame, false)
            }
            (Change::Knock, _) => Err("it changed"),
            (change, PlacedBody::Stand(_)) => {
                // A shot leaves the stand itself, and a blast only what it wore.
                let itself = matches!(change, Change::Shot);
                self.break_stand(world, &placed, Some(itself));
                Ok(())
            }
            _ => {
                self.break_hanging(world, &placed, false);
                Ok(())
            }
        }
    }
}
