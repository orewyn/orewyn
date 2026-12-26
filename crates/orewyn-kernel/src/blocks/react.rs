//! What a tick or a use of an item does to a world. A change that plugins can cancel applies
//! at once when nobody watches its event; otherwise it waits one tick to be decided
//! ([ADR-0209](../../../../docs/adr/ADR-0209-block-events-and-fluid-ticks.md)).

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::{Cause, Change, Reaction};

use super::Blocks;
use super::effects::Cue;
use super::write::Editor;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{BlockChange, Body};
use crate::kernel::falling::FUSE;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The events of the changes that blocks make by themselves.
const EVENTS: [(Cause, &str); 10] = [
    (Cause::Flow, "orewyn:block/flow"),
    (Cause::Spread, "orewyn:block/spread"),
    (Cause::Grow, "orewyn:block/grow"),
    (Cause::Explosion(None), "orewyn:block/explode"),
    (Cause::Burn, "orewyn:block/burn"),
    (Cause::Ignite, "orewyn:block/ignite"),
    (Cause::Fade, "orewyn:block/fade"),
    (Cause::Form, "orewyn:block/form"),
    (Cause::Decay, "orewyn:block/decay"),
    (Cause::Piston(0, 0), "orewyn:block/piston"),
];

const fn index(cause: Cause) -> usize {
    match cause {
        Cause::Flow => 0,
        Cause::Spread => 1,
        Cause::Grow => 2,
        Cause::Explosion(_) => 3,
        Cause::Burn => 4,
        Cause::Ignite => 5,
        Cause::Fade => 6,
        Cause::Form => 7,
        Cause::Decay => 8,
        Cause::Piston(..) => 9,
    }
}

/// Which causes have a plugin that watches their event.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Watched([bool; 10]);

impl Watched {
    pub(crate) fn watches(self, cause: Cause) -> bool {
        self.0[index(cause)]
    }
}

/// A change that waits for the plugins.
#[derive(Debug)]
pub(crate) struct Deferred {
    world: String,
    change: BlockChange,
}

/// Applies reactions in one world.
pub(crate) struct Reactor<'a> {
    pub editor: Editor<'a>,
    pub world: &'a str,
    /// The player whose use this is, if any.
    pub actor: Option<EntityId>,
    pub watched: Watched,
    pub deferred: &'a mut Vec<Deferred>,
}

impl Reactor<'_> {
    pub(crate) fn react(&mut self, reaction: Reaction) {
        for (pos, effect) in reaction.effects {
            let cue = Cue::new(pos, effect).by(self.actor);
            self.editor.changed.cues.push(cue);
        }
        // Before the blocks are set: the loot is that of what stands there now.
        for pos in reaction.washes {
            self.editor.drop_loot(pos);
        }
        for (pos, state) in reaction.blocks {
            self.editor.hear(pos, state, self.actor);
            self.editor.set(pos, state, true);
        }
        for change in reaction.changes {
            self.change(change);
        }
        for (pos, delay, priority) in reaction.ticks {
            self.editor.chunks.schedule_tick(pos, delay, priority);
        }
        for (pos, delay, priority) in reaction.fluid_ticks {
            self.editor.chunks.schedule_fluid_tick(pos, delay, priority);
        }
        for pos in reaction.breaks {
            self.editor.destroy(pos);
        }
        let air = self.editor.chunks.air();
        for pos in reaction.decays {
            self.change(Change {
                cause: Cause::Decay,
                from: pos,
                blocks: vec![(pos, air)],
            });
        }
        for pos in reaction.falls {
            self.editor.fall(pos);
        }
        self.editor.changed.spawns.extend(reaction.spawns);
        self.editor.changed.releases.extend(reaction.releases);
        for pos in reaction.primes {
            self.editor.light_tnt(pos, self.actor);
        }
    }

    fn change(&mut self, change: Change) {
        let Some(&(to, _)) = change.blocks.first() else {
            return;
        };
        if !self.watched.watches(change.cause) {
            self.editor.apply_all(change);
            return;
        }
        let Some(was) = self.editor.chunks.state(to) else {
            return;
        };
        self.deferred.push(Deferred {
            world: self.world.to_owned(),
            change: BlockChange::of(change, was),
        });
    }
}

impl BlockChange {
    /// What plugins decide on for `change`, whose first block is `was`.
    pub(super) fn of(change: Change, was: u32) -> Self {
        Self {
            from: change.from,
            blocks: change.blocks,
            was,
            cause: change.cause,
            owner: None,
        }
    }
}

impl Editor<'_> {
    /// Sets each block of a change that nothing holds back.
    pub(super) fn apply_all(&mut self, change: Change) {
        for (pos, state) in change.blocks {
            self.apply(change.cause, pos, state);
        }
    }

    /// Sets one block of a change. Fire that burns TNT primes it.
    fn apply(&mut self, cause: Cause, pos: Pos, state: u32) {
        let burnt = cause == Cause::Burn
            && self.chunks.state(pos).is_some_and(|s| {
                let provider = self.chunks.behaviour(s);
                provider.is_some_and(|b| b.is_explosive(s))
            });
        if burnt && self.spawn_tnt(pos, FUSE, None) {
            self.hiss(pos);
        }
        if cause == Cause::Decay {
            self.decay(pos);
            return;
        }
        self.hear(pos, state, None);
        if cause == Cause::Flow {
            self.wash_away(pos, state);
        }
        self.set(pos, state, true);
    }
}

impl Blocks {
    /// Drops the explosions and the held back changes of a world that starts over.
    pub(crate) fn forget_explosions(&mut self, world: &str) {
        self.blasts.retain(|(w, _)| w != world);
        self.deferred.retain(|d| d.world != world);
    }
}

impl State {
    pub(crate) fn watched_changes(&self) -> Watched {
        Watched(EVENTS.map(|(_, event)| self.watched(event)))
    }

    /// Holds a change back until the plugins have decided on it.
    pub(crate) fn defer_change(&mut self, world: &str, change: BlockChange) {
        self.blocks.deferred.push(Deferred {
            world: world.to_owned(),
            change,
        });
    }

    /// The events of the changes that the last tick held back.
    pub(crate) fn block_events(&mut self) -> Vec<New> {
        let watched = self.watched_changes();
        for (world, chunks) in &mut self.chunks {
            chunks.live.held.watched = watched;
            let held = std::mem::take(&mut chunks.live.held.changes);
            let deferred = held.into_iter().map(|change| Deferred {
                world: world.clone(),
                change,
            });
            self.blocks.deferred.extend(deferred);
        }
        std::mem::take(&mut self.blocks.deferred)
            .into_iter()
            .filter_map(|d| {
                d.change.blocks.first()?;
                Some(New {
                    event: EVENTS[index(d.change.cause)].1.to_owned(),
                    world: d.world,
                    body: Body::Block(d.change),
                    reply: None,
                })
            })
            .collect()
    }

    /// Sets the blocks of a change that nothing cancelled, unless the world moved on.
    pub(crate) fn apply_block_change(
        &mut self,
        world: &str,
        change: &BlockChange,
    ) -> Result<(), String> {
        let chunks = self.chunks.get_mut(world).ok_or("the world is gone")?;
        let &(to, _) = change.blocks.first().ok_or("an empty change")?;
        // A piston's event names how far it reaches; what must be unchanged is the piston.
        let at = match change.cause {
            Cause::Piston(..) => change.from,
            _ => to,
        };
        if chunks.state(at) != Some(change.was) {
            return Err("the block changed before the event was decided".to_owned());
        }
        if matches!(change.cause, Cause::Explosion(_)) {
            self.blow_block(world, to, change.cause, change.owner);
            return Ok(());
        }
        if let Cause::Piston(id, param) = change.cause {
            let block = chunks.block_of(change.was);
            chunks
                .live
                .pistons
                .approve((change.from, block, id, param), to);
            return Ok(());
        }
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = Editor::new(chunks, changed);
        for (pos, state) in &change.blocks {
            editor.apply(change.cause, *pos, *state);
        }
        Ok(())
    }
}
