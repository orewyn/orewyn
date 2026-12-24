//! What a tick or a use of an item does to a world. A change that plugins can cancel applies
//! at once when nobody watches its event; otherwise it waits one tick to be decided
//! ([ADR 0510](../../../../docs/adr/0510-block-events-and-fluid-ticks.md)).

use orewyn_shared::world::behaviour::{BlockView, Effect};
use orewyn_shared::world::ticks::{Cause, Change, Reaction};

use super::effects::Cue;
use super::write::Editor;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{BlockChange, Body};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The events of the changes that blocks make by themselves.
const EVENTS: [(Cause, &str); 3] = [
    (Cause::Flow, "orewyn:block/flow"),
    (Cause::Spread, "orewyn:block/spread"),
    (Cause::Grow, "orewyn:block/grow"),
];

const fn index(cause: Cause) -> usize {
    match cause {
        Cause::Flow => 0,
        Cause::Spread => 1,
        Cause::Grow => 2,
    }
}

/// Which causes have a plugin that watches their event.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Watched([bool; 3]);

/// A change that waits for the plugins.
#[derive(Debug)]
pub(crate) struct Deferred {
    world: String,
    cause: Cause,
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
            let except = self.actor.filter(|_| matches!(effect, Effect::Sound(_)));
            let cue = Cue::new(pos, effect).except(except);
            self.editor.changed.cues.push(cue);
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
        for pos in reaction.falls {
            self.editor.fall(pos);
        }
    }

    fn change(&mut self, change: Change) {
        let Some(&(to, _)) = change.blocks.first() else {
            return;
        };
        if !self.watched.0[index(change.cause)] {
            for (pos, state) in change.blocks {
                self.editor.hear(pos, state, None);
                self.editor.set(pos, state, true);
            }
            return;
        }
        let Some(was) = self.editor.chunks.state(to) else {
            return;
        };
        self.deferred.push(Deferred {
            world: self.world.to_owned(),
            cause: change.cause,
            change: BlockChange {
                from: change.from,
                blocks: change.blocks,
                was,
            },
        });
    }
}

impl State {
    pub(crate) fn watched_changes(&self) -> Watched {
        Watched(EVENTS.map(|(_, event)| self.watched(event)))
    }

    /// The events of the changes that the last tick held back.
    pub(crate) fn block_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.blocks.deferred)
            .into_iter()
            .filter_map(|d| {
                let &([x, _, z], _) = d.change.blocks.first()?;
                Some(New {
                    event: EVENTS[index(d.cause)].1.to_owned(),
                    region: self.parts.region_at(&d.world, x, z),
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
        if chunks.state(to) != Some(change.was) {
            return Err("the block changed before the event was decided".to_owned());
        }
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let mut editor = Editor::new(chunks, changed);
        for (pos, state) in &change.blocks {
            editor.hear(*pos, *state, None);
            editor.set(*pos, *state, true);
        }
        Ok(())
    }
}
