//! The world borders: read from the save the first time a world needs one, ticked while they
//! move, shown to the players of their world and saved
//! ([ADR-0255](../../../docs/adr/ADR-0255-the-kernel-ticks-and-enforces-the-world-border.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::PlayerCommand;
use crate::model::rules::BorderSlot;
use orewyn_shared::world::border::{Border, Bounds, Status};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod split;

/// How often a border that moves is saved, vanilla's autosave interval.
const SAVE_EVERY: u64 = 6000;

/// The borders of the worlds, by the ID of what keeps them: a world's own, or its save's.
#[derive(Debug, Default)]
pub(crate) struct Borders {
    all: BTreeMap<String, Border>,
    /// The borders that moved since they were saved.
    moved: BTreeSet<String>,
    /// The world whose border each player was last told.
    shown: BTreeMap<EntityId, String>,
}

fn id_of<'a>(slots: &'a BTreeMap<String, BorderSlot>, world: &'a str) -> &'a str {
    slots.get(world).map_or(world, |s| s.id.as_str())
}

impl Borders {
    /// The border of a world, read from its save the first time.
    fn of(&mut self, slots: &BTreeMap<String, BorderSlot>, world: &str) -> Border {
        let id = id_of(slots, world);
        if let Some(border) = self.all.get(id) {
            return *border;
        }
        let border = slots
            .get(world)
            .map(|s| s.saved.read())
            .transpose()
            .unwrap_or_else(|e| {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the world border was not read"
                );
                None
            })
            .flatten()
            .unwrap_or_default();
        self.all.insert(id.to_owned(), border);
        border
    }
}

impl Borders {
    /// Drops the border of a world that keeps its own.
    pub(crate) fn forget(&mut self, world: &str) {
        self.all.remove(world);
        self.moved.remove(world);
    }
}

impl State {
    /// The border of a world.
    pub(crate) fn border_of(&mut self, world: &str) -> Border {
        self.borders.of(&self.commands.borders, world)
    }

    /// The square that the border of a player's world allows.
    pub(crate) fn bounds_of(&mut self, player: EntityId) -> Option<Bounds> {
        let world = self.members.get(&player)?;
        Some(self.borders.of(&self.commands.borders, world).bounds())
    }

    /// Replaces the border of a world, saves it, and tells the players.
    pub(crate) fn set_border(&mut self, world: &str, border: Border) {
        let id = id_of(&self.commands.borders, world).to_owned();
        self.borders.all.insert(id.clone(), border);
        self.borders.moved.insert(id);
        self.save_borders();
        self.borders.shown.clear();
        self.settings_changed(world, "border");
    }

    /// One tick of every border, and the border for the players who need it.
    pub(crate) fn tick_borders(&mut self) {
        let mut ticked = BTreeSet::new();
        for world in self.worlds.list() {
            let mut border = self.border_of(&world);
            let id = id_of(&self.commands.borders, &world);
            let moves = border.status() != Status::Stationary && !self.ticking.stands();
            if moves && ticked.insert(id.to_owned()) {
                border.tick();
                self.borders.all.insert(id.to_owned(), border);
                self.borders.moved.insert(id.to_owned());
            }
        }
        let due: Vec<(EntityId, String)> = self
            .members
            .iter()
            .filter(|(p, w)| self.borders.shown.get(p) != Some(w))
            .map(|(p, w)| (*p, w.clone()))
            .collect();
        for (player, world) in due {
            let command = PlayerCommand::Border(Box::new(self.border_of(&world)));
            // Left out of replay records, as the time is: it starts from a file.
            self.send_unrecorded(player, command);
            self.borders.shown.insert(player, world);
        }
        if self.autosaves() && self.tick.is_multiple_of(SAVE_EVERY) {
            self.save_borders();
        }
    }

    /// Writes each border that moved and has a save, and returns what was not written; that
    /// is tried again.
    pub(crate) fn save_borders(&mut self) -> Vec<String> {
        let moved = std::mem::take(&mut self.borders.moved);
        let mut written = BTreeSet::new();
        let mut failed = Vec::new();
        for (world, slot) in &self.commands.borders {
            if moved.contains(&slot.id)
                && written.insert(&slot.id)
                && let Some(border) = self.borders.all.get(&slot.id)
                && let Err(e) = slot.saved.write(border)
            {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the world border was not saved"
                );
                self.borders.moved.insert(slot.id.clone());
                failed.push(format!("the world border of {world}"));
            }
        }
        self.save_failed(failed.len() as u64);
        failed
    }
}
