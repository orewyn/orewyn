//! What a plugin asks of `host:sensors/query` and what comes back, with their byte forms.
//! A mob learns what vanilla's `NearestLivingEntitySensor` and `PlayerSensor` would write
//! in its memories.

use crate::world::Vec3;
use alloc::string::String;
use alloc::vec::Vec;

use crate::world::db::records;

/// The most mobs that the queries of one plugin name in one tick.
pub const MAX_SENSE_QUERIES: usize = 4096;

/// The largest follow range of a query, in blocks: vanilla sees no further.
pub const MAX_SENSE_RANGE: f32 = 128.0;

/// The most entities in each list of an answer: the nearest ones.
pub const MAX_SENSED: usize = 256;

/// What the error of a refused call starts with when the plugin asked for too many mobs.
pub const BUSY: &str = "busy";

/// What one mob wants to know.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SenseQuery {
    /// The number of the query, which the answer has too.
    pub id: u32,
    /// The mob: an entity that the plugin spawned in the world of the call.
    pub number: u32,
    /// Vanilla's follow range attribute of the mob, in blocks.
    pub follow_range: f32,
    /// What the mob attacks now, which it sees also when that is hard to see: the `uuid`
    /// of an earlier answer. Vanilla's `ATTACK_TARGET` memory.
    pub attack_target: Option<u128>,
}

impl SenseQuery {
    /// A query for the mob with this number, with vanilla's default follow range of 16.
    #[must_use]
    pub const fn new(id: u32, number: u32) -> Self {
        Self {
            id,
            number,
            follow_range: 16.0,
            attack_target: None,
        }
    }
}

/// One entity that a mob learned of.
#[derive(Debug, Clone, PartialEq)]
pub struct Sensed {
    /// The UUID of the player or the entity.
    pub uuid: u128,
    /// The entity type without `minecraft:`. It is `player` for a player.
    pub kind: String,
    /// The number, when the plugin that asks spawned it.
    pub number: Option<u32>,
    /// Where its feet are.
    pub position: Vec3,
    /// Whether the mob sees it: in range for how well it shows, with a line of sight.
    pub visible: bool,
    /// Whether the mob can attack it and sees it.
    pub attackable: bool,
}

/// What one mob sees, each list from the nearest to the farthest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Senses {
    /// The living entities, players too, whose box is in the box of the mob widened by
    /// its follow range.
    pub entities: Vec<Sensed>,
    /// The players within follow range of the mob, spectators left out.
    pub players: Vec<Sensed>,
}

impl Senses {
    /// The nearest player that the mob sees.
    #[must_use]
    pub fn nearest_visible_player(&self) -> Option<&Sensed> {
        self.players.iter().find(|p| p.visible)
    }

    /// The nearest player that the mob can attack.
    #[must_use]
    pub fn nearest_attackable_player(&self) -> Option<&Sensed> {
        self.players.iter().find(|p| p.attackable)
    }
}

/// The answer to one query.
#[derive(Debug, Clone, PartialEq)]
pub struct SenseAnswer {
    /// The number of the query.
    pub id: u32,
    /// What the mob sees. `None` is when the plugin has no living entity of that number.
    pub senses: Option<Senses>,
}

records! {
    SenseQuery { id, number, follow_range, attack_target }
    Sensed { uuid, kind, number, position, visible, attackable }
    Senses { entities, players }
    SenseAnswer { id, senses }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::db::{decode, encode};

    #[test]
    fn a_query_and_an_answer_round_trip() {
        let mut query = SenseQuery::new(7, 3);
        query.attack_target = Some(u128::MAX - 5);
        let queries = Vec::from([query, SenseQuery::new(8, 4)]);
        assert_eq!(decode(&encode(&queries)), Some(queries));
        let seen = Sensed {
            uuid: 1 << 100,
            kind: "player".into(),
            number: Some(9),
            position: Vec3::new(0.5, -64.0, 2.0),
            visible: true,
            attackable: false,
        };
        let answer = SenseAnswer {
            id: 7,
            senses: Some(Senses {
                entities: Vec::from([seen.clone()]),
                players: Vec::from([seen]),
            }),
        };
        assert_eq!(decode(&encode(&answer)), Some(answer));
    }
}

#[cfg(test)]
mod hostile {
    use proptest::prelude::*;

    use super::*;
    use crate::world::db::decode;

    proptest! {
        #[test]
        fn any_bytes_decode_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
            let _ = decode::<Vec<SenseQuery>>(&bytes);
            let _ = decode::<Vec<SenseAnswer>>(&bytes);
        }
    }
}
