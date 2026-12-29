//! `orewyn:block/piston`: a move waits until the plugins that watch it have let it through,
//! whether a behaviour of the core moves or a claim does
//! ([ADR-2548](../../../../../docs/adr/ADR-2548-a-claimed-piston-asks-before-it-moves.md)).

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::ticks::Cause;

use super::Event;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::wire::BlockChange;

impl WorldChunks {
    fn watches_pistons(&self, (_, _, id, param): Event) -> bool {
        self.live.held.watched.watches(Cause::Piston(id, param))
    }

    /// Raises the event of a move to `to` by the piston of `state`. A move that nothing
    /// cancels raises its block event again.
    fn hold_move(&mut self, (pos, _, id, param): Event, state: u32, to: Pos) {
        self.live.held.changes.push(BlockChange {
            from: pos,
            blocks: vec![(to, state)],
            was: state,
            cause: Cause::Piston(id, param),
            owner: None,
        });
    }

    /// Whether the claimed piston of `event` may move as far as `to` now. If the plugins
    /// have yet to decide, the move is held.
    pub(crate) fn claimed_can_move(&mut self, event: Event, state: u32, to: Pos) -> bool {
        if !self.watches_pistons(event) {
            return true;
        }
        if self.live.pistons.offered.get(&event) == Some(&to) {
            self.live.pistons.offered.remove(&event);
            return true;
        }
        self.hold_move(event, state, to);
        false
    }
}

impl Editor<'_> {
    /// Holds the move of a piston of the core back while a plugin watches the event and has
    /// not let a move with this reach through.
    pub(super) fn holds_piston(&mut self, event: Event, state: u32, approved: Option<Pos>) -> bool {
        let (pos, _, id, _) = event;
        if !self.chunks.watches_pistons(event) {
            return false;
        }
        let mut reach = None;
        self.live(state, |live, level| {
            reach = live.piston_reach(level, pos, id);
        });
        let Some(to) = reach.filter(|to| approved != Some(*to)) else {
            return false;
        };
        self.chunks.hold_move(event, state, to);
        true
    }
}
