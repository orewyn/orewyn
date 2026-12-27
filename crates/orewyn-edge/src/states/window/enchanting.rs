//! The values of an enchanting table screen.

use crate::model::item::EnchantingScreen;
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The ten values of an enchanting table: three costs, the seed, then the enchantment
/// and the level that each button names.
pub(super) async fn send(
    io: &mut Io<marker::Play>,
    id: i32,
    screen: EnchantingScreen,
) -> Result<(), EdgeError> {
    let [first, second, third] = screen.offers;
    let short = |v: i32| i16::try_from(v).unwrap_or(-1);
    let clue = |o: (i32, Option<(i32, i32)>)| o.1.unwrap_or((-1, -1));
    let clues = [first, second, third].map(clue);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a property is 16 bits; the client only draws runes from the seed"
    )]
    let seed = screen.seed as i16;
    let values = [
        short(first.0),
        short(second.0),
        short(third.0),
        seed,
        short(clues[0].0),
        short(clues[1].0),
        short(clues[2].0),
        short(clues[0].1),
        short(clues[1].1),
        short(clues[2].1),
    ];
    for (property, value) in (0..).zip(values) {
        io.send(&ContainerSetData {
            container_id: VarInt(id),
            id: property,
            value,
        })
        .await?;
    }
    Ok(())
}
