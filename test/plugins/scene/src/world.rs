//! The settings of a world, each with its value as `/gamerule`, `/time set`, `/weather`,
//! `/tick freeze`, `/difficulty`, `/worldborder` and `/forceload add` write them.

use core::str::FromStr;

use orewyn::display::Weather;
use orewyn::prelude::*;
use orewyn::world_settings::Difficulty;

pub(crate) fn set(
    ctx: &mut Ctx,
    world: WorldHandle,
    setting: &str,
    value: &str,
) -> Result<(), Error> {
    let mut words = value.split_whitespace();
    match setting {
        "gamerule" => {
            let rule = next::<&str>(&mut words)?;
            ctx.set_game_rule(world, rule, next::<&str>(&mut words)?)
        }
        "time" => ctx.set_world_time(world, number(&mut words)?),
        // The weather and the ticks it lasts. 0 lasts as long as vanilla draws.
        "weather" => {
            let name = next::<&str>(&mut words)?;
            let ticks = words.clone().next().map(|_| number(&mut words));
            ctx.set_world_weather(world, weather(name)?, ticks.transpose()?.unwrap_or(0))
        }
        "freeze" => ctx.set_frozen(value == "true"),
        "difficulty" => {
            let difficulty = Difficulty::parse(value).ok_or_else(|| bad(value))?;
            ctx.set_difficulty(world, difficulty)
        }
        // The centre `x z` and the width.
        "border" => {
            let centre = [number(&mut words)?, 0.0, number(&mut words)?];
            ctx.set_border_center(world, centre)?;
            ctx.set_border_size(world, number(&mut words)?, 0)
        }
        // The block `x z` whose chunk is forced.
        _ => {
            let [x, z]: [i32; 2] = [number(&mut words)?, number(&mut words)?];
            ctx.add_forced_chunk(
                world,
                ChunkPos {
                    x: x >> 4,
                    z: z >> 4,
                },
            )
        }
    }
}

pub(crate) fn ask(
    ctx: &Ctx,
    world: WorldHandle,
    what: &str,
) -> Result<alloc::string::String, Error> {
    let mut words = what.split_whitespace();
    if next::<&str>(&mut words)? != "block" {
        return ctx.game_rule(world, what);
    }
    let [x, y, z] = [
        number(&mut words)?,
        number(&mut words)?,
        number(&mut words)?,
    ];
    let at = BlockPos { x, y, z };
    let state = ctx.blocks(world, &[at])?.into_iter().flatten().next();
    ctx.block_state_name(state.ok_or_else(|| bad(what))?)
}

fn weather(name: &str) -> Result<Weather, Error> {
    [Weather::Clear, Weather::Rain, Weather::Thunder]
        .into_iter()
        .find(|w| w.name() == name)
        .ok_or_else(|| bad(name))
}

fn bad(text: &str) -> Error {
    Error::new(alloc::format!("`{text}` is no value of this setting"))
}

fn next<'a, T: From<&'a str>>(words: &mut impl Iterator<Item = &'a str>) -> Result<T, Error> {
    words.next().map(T::from).ok_or_else(|| bad(""))
}

fn number<'a, T>(words: &mut impl Iterator<Item = &'a str>) -> Result<T, Error>
where
    T: FromStr,
    T::Err: core::fmt::Display,
{
    let word: &str = next(words)?;
    word.parse()
        .map_err(|error| Error::new(alloc::format!("`{word}`: {error}")))
}
