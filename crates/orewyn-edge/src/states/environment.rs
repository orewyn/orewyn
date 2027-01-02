//! The time, weather and border that the client shows: the world's own, as the
//! kernel tells them, unless a plugin set others for this player
//! ([ADR-0366](../../../../docs/adr/ADR-0366-per-player-environment.md)).

use crate::model::time::TimeShown;
use crate::model::{
    EnvironmentChange, PlayerBorder, PlayerCommand, PlayerTime, Weather, WeatherShown,
};
use crate::protocol::generated::play::clientbound::{TickingState, TickingStep};
use crate::protocol::{VarInt, marker};
use orewyn_shared::world::border::Border;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::{border, time, weather};

/// The ticks after which the day and the moon's phase repeat.
const MOON_CYCLE: u64 = 8 * 24_000;

/// What the world shows, and what a plugin shows in its place.
#[derive(Debug, Default)]
pub(crate) struct Environment {
    /// The last `(game, day, rate)` of the world.
    world_time: Option<(u64, u64, f32)>,
    world_border: Option<Box<Border>>,
    time: Option<PlayerTime>,
    /// How far a moving time is ahead of the world's, once that is known.
    ahead: Option<u64>,
    /// Whether the world rains, and how hard it rains and thunders.
    world_weather: (bool, f32, f32),
    weather: Option<Weather>,
    border: Option<PlayerBorder>,
}

impl Environment {
    /// Runs a time, weather, border or environment command; another command does nothing.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Time(TimeShown::World { game, day, rate }) => {
                self.world_time = Some((game, day, rate));
                self.send_time(io).await
            }
            PlayerCommand::Border(world) => {
                self.world_border = Some(world);
                if self.border.is_some() {
                    return Ok(());
                }
                self.send_border(io).await
            }
            PlayerCommand::Time(TimeShown::Ticking { rate, frozen }) => Ok(io
                .send(&TickingState {
                    tick_rate: rate,
                    frozen,
                })
                .await?),
            PlayerCommand::Time(TimeShown::Step(steps)) => {
                let steps = i32::try_from(steps).unwrap_or(i32::MAX);
                Ok(io
                    .send(&TickingStep {
                        steps: VarInt(steps),
                    })
                    .await?)
            }
            PlayerCommand::Weather(shown) => {
                let (raining, rain, thunder) = &mut self.world_weather;
                match shown {
                    WeatherShown::Raining(on) => *raining = on,
                    WeatherShown::Rain(level) => *rain = level,
                    WeatherShown::Thunder(level) => *thunder = level,
                }
                if self.weather.is_some() {
                    return Ok(());
                }
                weather::send(io, shown).await
            }
            PlayerCommand::Environment(change) => self.change(io, change).await,
            _ => Ok(()),
        }
    }

    /// Takes away the weather and the border that the client shows.
    pub(crate) async fn clear(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        let rains = self.world_weather != Default::default() || self.weather.is_some();
        let bounded = self.world_border.is_some() || self.border.is_some();
        *self = Self::default();
        if rains {
            send_weather(io, Default::default()).await?;
        }
        if bounded {
            border::send(io, &Border::default()).await?;
        }
        Ok(())
    }

    /// After a move to another world with no respawn: stops the rain of the world left.
    /// The kernel tells the new world's weather after this if it rains there.
    pub(crate) async fn left(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        let rained = self.world_weather != Default::default();
        self.world_weather = Default::default();
        if rained && self.weather.is_none() {
            send_weather(io, Default::default()).await?;
        }
        Ok(())
    }

    /// After a respawn. In a new level the client lost the weather and border of
    /// the old one, and the kernel tells the new world's weather after this if it
    /// rains there.
    pub(crate) async fn respawned(
        &mut self,
        io: &mut Io<marker::Play>,
        new_level: bool,
    ) -> Result<(), EdgeError> {
        if !new_level {
            return Ok(());
        }
        self.world_weather = Default::default();
        if let Some(own) = self.weather {
            send_weather(io, shown(own)).await?;
        }
        if self.border.is_some() {
            self.send_border(io).await?;
        }
        Ok(())
    }

    async fn change(
        &mut self,
        io: &mut Io<marker::Play>,
        change: EnvironmentChange,
    ) -> Result<(), EdgeError> {
        match change {
            EnvironmentChange::Time(time) => {
                (self.time, self.ahead) = (time, None);
                self.send_time(io).await
            }
            EnvironmentChange::Weather(own) => {
                self.weather = own;
                send_weather(io, own.map_or(self.world_weather, shown)).await
            }
            EnvironmentChange::Border(border) => {
                self.border = border;
                self.send_border(io).await
            }
        }
    }

    /// Sends the time the client is to show, once the world's is known.
    async fn send_time(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        let Some((game, world, rate)) = self.world_time else {
            return Ok(());
        };
        let (day, rate) = match self.time {
            None => (world, rate),
            Some(t) if !t.moves => (t.day, 0.0),
            Some(t) => {
                let ahead = *self.ahead.get_or_insert_with(|| {
                    (t.day % MOON_CYCLE + MOON_CYCLE - world % MOON_CYCLE) % MOON_CYCLE
                });
                (world.saturating_add(ahead), rate)
            }
        };
        time::send(io, game, day, rate).await
    }

    async fn send_border(&self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        if let Some(own) = self.border {
            let mut shown = Border::default();
            shown.set_center(own.center.0, own.center.1);
            shown.set_size(own.size);
            shown.warning_blocks = own.warning_blocks;
            return border::send(io, &shown).await;
        }
        match &self.world_border {
            Some(world) => border::send(io, world).await,
            None => Ok(()),
        }
    }
}

/// Whether it rains, and how hard it rains and thunders.
const fn shown(weather: Weather) -> (bool, f32, f32) {
    match weather {
        Weather::Clear => (false, 0.0, 0.0),
        Weather::Rain => (true, 1.0, 0.0),
        Weather::Thunder => (true, 1.0, 1.0),
    }
}

async fn send_weather(
    io: &mut Io<marker::Play>,
    (raining, rain, thunder): (bool, f32, f32),
) -> Result<(), EdgeError> {
    // The levels come last: they are what the client draws, and the event resets them.
    for shown in [
        WeatherShown::Raining(raining),
        WeatherShown::Rain(rain),
        WeatherShown::Thunder(thunder),
    ] {
        weather::send(io, shown).await?;
    }
    Ok(())
}
