//! `weather`: sets the weather of the sender's world, with vanilla's messages.

use crate::model::command::Invocation;
use orewyn_shared::world::ticks::TickRandom;

use super::Source;
use super::worldborder::ticks;
use crate::kernel::tick::State;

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
    let weather = st.weather_of(&world);
    let message = match i.syntax {
        0 | 1 => {
            weather.set_clear(duration, &mut random);
            "Set the weather to clear"
        }
        2 | 3 => {
            weather.set_rain(duration, &mut random);
            "Set the weather to rain"
        }
        _ => {
            weather.set_thunder(duration, &mut random);
            "Set the weather to rain & thunder"
        }
    };
    st.success(by, message);
}
