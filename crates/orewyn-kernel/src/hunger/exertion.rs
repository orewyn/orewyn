//! What a player did that costs food, kept for the plugins that listen and told them in the
//! next tick ([ADR-0568](../../../../docs/adr/ADR-0568-a-plugin-runs-hunger.md)).

use crate::kernel::events::chain::New;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A player did things that cost food.
const EXERTION: &str = "orewyn:player/exertion";

/// Why a player spent exhaustion. The order is that of the payload.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Exertion {
    Jump,
    Sprint,
    Swim,
    Mine,
    Attack,
    Hurt,
    Lunge,
    Effect,
}

/// The vanilla exhaustion of each [`Exertion`] since the plugins were last told.
pub(crate) type Spent = [f32; 8];

impl State {
    /// Keeps what a player spent while a plugin listens.
    pub(super) fn note_exertion(&mut self, player: EntityId, cause: Exertion, amount: f32) {
        if amount > 0.0 && self.watched(EXERTION) {
            self.fighter(player).hunger.spent[cause as usize] += amount;
        }
    }

    /// One event for each player that spent something.
    pub(crate) fn exertion_events(&mut self) -> Vec<New> {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        let mut events = Vec::new();
        for player in players {
            let spent = std::mem::take(&mut self.fighter(player).hunger.spent);
            if spent.iter().any(|amount| *amount > 0.0) {
                let rest: Vec<u8> = spent.iter().flat_map(|a| a.to_le_bytes()).collect();
                events.push(self.player_event(EXERTION, player, &rest));
            }
        }
        events
    }
}
