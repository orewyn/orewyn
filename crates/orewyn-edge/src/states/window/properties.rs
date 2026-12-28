//! The data slots of a screen: numbers that a client shows beside its items.

use crate::model::Effect;
use crate::model::item::{BeaconData, CrafterScreen, EnchantingScreen, Timers};
use crate::protocol::generated::play::clientbound::ContainerSetData;
use crate::protocol::{VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Sends the data slots of a window from the first one on.
pub(crate) async fn send(
    io: &mut Io<marker::Play>,
    id: i32,
    values: impl IntoIterator<Item = i16>,
) -> Result<(), EdgeError> {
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

/// The three values of a beacon: its layers, then each power as its effect ID plus one, or
/// 0 for none.
pub(super) fn beacon(beacon: BeaconData) -> [i16; 3] {
    // The effects are declared in the order of their IDs.
    let power = |p: Option<Effect>| p.map_or(0, |p| p as i16 + 1);
    [
        beacon.levels.into(),
        power(beacon.primary),
        power(beacon.secondary),
    ]
}

/// The data slots of a crafter: nine for the disabled slots, then the signal.
pub(super) fn crafter(crafter: &CrafterScreen) -> impl Iterator<Item = i16> {
    let disabled = crafter.disabled;
    let slots = (0..9).map(move |slot| i16::from(disabled & 1 << slot != 0));
    slots.chain([i16::from(crafter.powered)])
}

/// The ten values of an enchanting table: three costs, the seed, then the enchantment
/// and the level that each button names.
pub(super) fn enchanting(screen: EnchantingScreen) -> [i16; 10] {
    let [first, second, third] = screen.offers;
    let short = |v: i32| i16::try_from(v).unwrap_or(-1);
    let clue = |o: (i32, Option<(i32, i32)>)| o.1.unwrap_or((-1, -1));
    let clues = [first, second, third].map(clue);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a property is 16 bits; the client only draws runes from the seed"
    )]
    let seed = screen.seed as i16;
    [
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
    ]
}

/// The four values of a furnace (the fuel left and its whole, the progress and its whole) or
/// of a brewing stand (the time left, the fuel left, and the whole of each).
pub(super) fn timers(t: Timers) -> [i16; 4] {
    let values = match t {
        Timers::Furnace(t) => [t.lit, t.lit_total, t.cooked, t.cook_total],
        Timers::Brewing(t) => [t.brew_time, t.fuel, t.total_brew_time, t.total_fuel],
    };
    values.map(|value| i16::try_from(value).unwrap_or(i16::MAX))
}
