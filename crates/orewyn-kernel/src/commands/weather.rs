//! `weather`: sets the weather of the sender's world, with vanilla's messages.

use crate::model::command::Invocation;
use orewyn_shared::world::ticks::TickRandom;

use super::Source;
use super::worldborder::ticks;
use crate::kernel::tick::State;
use crate::kernel::worlds::WeatherKind;

pub(super) fn weather(st: &mut State, by: &Source, i: &Invocation) {
    let duration = match i
        .args
        .get("duration")
        .map(String::as_str)
        .map(ticks)
        .transpose()
    {
        Ok(Some(0)) => return st.reply(by, "The tick count must not be less than 1"),
        Ok(ticks) => ticks.map(|t| i32::try_from(t).unwrap_or(i32::MAX)),
        Err(why) => return st.reply(by, &why),
    };
    let world = by.world.clone();
    let mut random = TickRandom::new(&[st.tick, 0x57EA]);
    let (kind, message) = match i.syntax {
        0 | 1 => (WeatherKind::Clear, "Set the weather to clear"),
        2 | 3 => (WeatherKind::Rain, "Set the weather to rain"),
        _ => (WeatherKind::Thunder, "Set the weather to rain & thunder"),
    };
    st.set_weather(&world, kind, duration, &mut random);
    st.success(by, message);
}
