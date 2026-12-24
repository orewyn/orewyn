//! The time, weather and border that the client shows: the world's own, as the
//! kernel tells them, unless a plugin set others for this player
//! ([ADR i0519](../../../../docs/adr/i0519-per-player-environment.md)).

use crate::model::{EnvironmentChange, PlayerBorder, PlayerCommand, PlayerTime, Weather};
use crate::protocol::generated::play::clientbound::GameEvent;
use crate::protocol::marker;
use orewyn_shared::world::border::Border;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::{border, time};

const START_RAINING: u8 = 1;
const STOP_RAINING: u8 = 2;
const RAIN_LEVEL: u8 = 7;
const THUNDER_LEVEL: u8 = 8;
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
    weather: Option<Weather>,
    border: Option<PlayerBorder>,
}

impl Environment {
    /// Runs a time, border or environment command; another command does nothing.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Time { game, day, rate } => {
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
            PlayerCommand::Environment(change) => self.change(io, change).await,
            _ => Ok(()),
        }
    }

    /// Sends what the client lost with its old level, after a respawn in a new one.
    pub(crate) async fn resend(&self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        if let Some(weather) = self.weather {
            send_weather(io, weather).await?;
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
            EnvironmentChange::Weather(weather) => {
                self.weather = weather;
                // ponytail: the world has no weather yet, so its own is clear. Upgrade
                // path: #256 sends the world's weather through here, as the time is.
                send_weather(io, weather.unwrap_or(Weather::Clear)).await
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

async fn send_weather(io: &mut Io<marker::Play>, weather: Weather) -> Result<(), EdgeError> {
    let (event, rain, thunder) = match weather {
        Weather::Clear => (STOP_RAINING, 0.0, 0.0),
        Weather::Rain => (START_RAINING, 1.0, 0.0),
        Weather::Thunder => (START_RAINING, 1.0, 1.0),
    };
    // The levels come last: they are what the client draws, and the event resets them.
    for (event, param) in [(event, 0.0), (RAIN_LEVEL, rain), (THUNDER_LEVEL, thunder)] {
        io.send(&GameEvent { event, param }).await?;
    }
    Ok(())
}
