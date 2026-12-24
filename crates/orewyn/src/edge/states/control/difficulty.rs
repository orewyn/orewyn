//! The difficulty, which the client's menu shows.

use crate::model::Difficulty;
use crate::protocol::generated::play::clientbound::ChangeDifficulty;
use crate::protocol::generated::types::Difficulty as Shown;
use crate::protocol::marker;

use crate::edge::{error::EdgeError, io::Io};

/// Tells the client the difficulty. orewyn's worlds are not locked.
pub(super) async fn show(
    io: &mut Io<marker::Play>,
    difficulty: Difficulty,
) -> Result<(), EdgeError> {
    let difficulty = match difficulty {
        Difficulty::Peaceful => Shown::Peaceful,
        Difficulty::Easy => Shown::Easy,
        Difficulty::Normal => Shown::Normal,
        Difficulty::Hard => Shown::Hard,
    };
    io.send(&ChangeDifficulty {
        difficulty,
        locked: false,
    })
    .await
}
