//! What a client sees after the join: world changes and system messages.

use std::time::Duration;

use orewyn_net::NetError;
use orewyn_protocol::generated::play::Clientbound;
use orewyn_protocol::generated::play::serverbound::{AcceptTeleportation, KeepAlive, PlayerLoaded};

use crate::client::TestClient;
use crate::error::ClientError;
use crate::markup::markup;
use crate::shown::simple;

/// Something the instance showed the client.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    /// A world change: `respawn`, the spawn position, and level chunks load start.
    Respawn {
        /// The dimension name.
        dimension: String,
        /// Where the client was put.
        position: (f64, f64, f64),
        /// Whether `level_chunks_load_start` followed.
        chunks_load_start: bool,
    },
    /// A system message, as [`crate::markup`]: its text, with `[colour]`
    /// before a coloured span and `*` around a bold one.
    Message(String),
    /// A custom payload: its channel and its bytes.
    Payload(String, Vec<u8>),
    /// The action bar, as markup.
    ActionBar(String),
    /// A title: the title and the subtitle, as markup, and the times in ticks.
    Title {
        /// The large line.
        title: String,
        /// The line below it.
        subtitle: String,
        /// Fade in, stay and fade out.
        times: (i32, i32, i32),
    },
    /// The instance disconnected the client.
    Disconnected(String),
    /// A teleport outside a world change: a setback. The client does not
    /// confirm it; call [`TestClient::confirm_teleport`].
    Teleport {
        /// The teleport ID.
        id: i32,
        /// The target.
        position: (f64, f64, f64),
        /// `(yaw, pitch)`.
        rotation: (f32, f32),
    },
    /// A boss bar appeared: its name as markup, how full, and its colour.
    BossBar {
        /// The name.
        name: String,
        /// From 0 to 1.
        progress: f32,
        /// The colour, such as `Red`.
        color: String,
    },
    /// A boss bar's name changed.
    BossBarName(String),
    /// A boss bar's progress changed.
    BossBarProgress(f32),
    /// A boss bar went away.
    BossBarRemoved,
    /// The sidebar's title, as markup: when it appears or changes.
    Sidebar(String),
    /// A sidebar line, as markup, with its score: the highest is at the top.
    SidebarLine(String, i32),
    /// A sidebar line went away.
    SidebarLineRemoved,
    /// The sidebar went away.
    SidebarRemoved,
    /// A team was added or changed: its prefix and suffix as markup, and its colour, such as `Red`.
    Team {
        /// The team's name on the client.
        name: String,
        /// Before each member's name.
        prefix: String,
        /// After each member's name.
        suffix: String,
        /// The colour, if any.
        color: Option<String>,
        /// The members, when the team is added; empty when it changes.
        members: Vec<String>,
    },
    /// Players joined a team: the team, then their names.
    TeamJoined(String, Vec<String>),
    /// Players left a team.
    TeamLeft(String, Vec<String>),
    /// A team was removed.
    TeamRemoved(String),
    /// Particles: the particle, such as `Flame`, the centre, the spread and the count.
    Particles(String, (f64, f64, f64), (f32, f32, f32), i32),
    /// A level event: its number, the block, the data and whether it is heard everywhere.
    LevelEvent(i32, (i32, i32, i32), i32, bool),
    /// A sound: its ID in the sound registry, the place, the volume and the pitch.
    Sound(i32, (f64, f64, f64), f32, f32),
    /// A sound sent by name, at a place.
    PlayedSound {
        /// `namespace:path`.
        name: String,
        /// The volume slider, such as `Player`.
        category: String,
        /// The place.
        at: (f64, f64, f64),
        /// The volume.
        volume: f32,
        /// The pitch.
        pitch: f32,
        /// The seed.
        seed: i64,
    },
    /// A sound that follows an entity, sent by name.
    EntitySound {
        /// `namespace:path`.
        name: String,
        /// The volume slider.
        category: String,
        /// The entity's ID on this client.
        entity: i32,
        /// The volume.
        volume: f32,
        /// The pitch.
        pitch: f32,
        /// The seed.
        seed: i64,
    },
    /// The instance stopped sounds: of this name, of this category, both or all.
    SoundStopped {
        /// The sound, or every one.
        name: Option<String>,
        /// The volume slider, or every one.
        category: Option<String>,
    },
    /// A block event: the block, its two bytes and the ID in the block registry.
    BlockEvent((i32, i32, i32), u8, u8, i32),
    /// A ping with this number, from a plugin or, after each tick, from a test harness that
    /// asks (`orewyn_model::tick_mark`). The client does not answer it; call [`TestClient::pong`].
    Ping(i32),
    /// The instance answered a dig or a use with this sequence number.
    BlockAck(i32),
    /// The game mode changed to this vanilla ID (0 survival to 3 spectator).
    GameMode(u8),
    /// A menu screen opened: its rows of 9 slots and its title as markup.
    MenuOpened {
        /// Rows.
        rows: i32,
        /// The title.
        title: String,
    },
    /// The items of the open menu, when they are sent.
    MenuItems(Vec<crate::menu::ShownItem>),
    /// The instance closed the menu.
    MenuClosed,
    /// A container screen opened: its window and its ID in the menu registry.
    ScreenOpened {
        /// The window.
        window: i32,
        /// The ID in the menu registry.
        menu: i32,
    },
    /// The contents of the inventory or of a container.
    Screen(crate::inventory::Screen),
    /// A number of a screen, such as the progress of a furnace.
    ScreenData(i16, i16),
    /// The instance selected a hotbar slot.
    HeldSlot(i32),
    /// The experience bar.
    Experience {
        /// The part of the next level, 0 to 1.
        progress: f32,
        /// The level.
        level: i32,
        /// All points ever collected.
        total: i32,
    },
    /// Completions: where they start, how much they replace, and the words.
    Suggestions(i32, i32, Vec<String>),
    /// The abilities packet.
    Abilities {
        /// May start flying.
        may_fly: bool,
        /// Flies now.
        flying: bool,
        /// Breaks blocks at once.
        instabuild: bool,
        /// The flying speed.
        fly_speed: f32,
    },
}

impl TestClient {
    /// Reads play packets until a world change, a system message or a
    /// disconnect, answering keep-alives. `None` when `time` runs out.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn next_seen(&mut self, time: Duration) -> Result<Option<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut pending: Option<Pending> = None;
        let (mut subtitle, mut times) = (String::new(), (10, 70, 20));
        loop {
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(None),
                Ok(p) => p?,
            };
            match packet {
                Clientbound::KeepAlive(k) => self.send_packet(&KeepAlive { id: k.id }).await?,
                Clientbound::SetTitlesAnimation(a) => times = (a.fade_in, a.stay, a.fade_out),
                Clientbound::SetSubtitleText(s) => subtitle = markup(&s.text),
                Clientbound::SetTitleText(t) => {
                    return Ok(Some(Seen::Title {
                        title: markup(&t.text),
                        subtitle: core::mem::take(&mut subtitle),
                        times,
                    }));
                }
                Clientbound::Respawn(r) => {
                    pending = Some((r.spawn.dimension.to_string(), None, false));
                }
                Clientbound::PlayerPosition(p) if pending.is_some() => {
                    let pos = &p.change.position;
                    self.send_packet(&AcceptTeleportation {
                        id: p.id,
                        x: pos.x,
                        y: pos.y,
                        z: pos.z,
                        y_rot: p.change.y_rot,
                        x_rot: p.change.x_rot,
                    })
                    .await?;
                    self.send_packet(&PlayerLoaded).await?;
                    if let Some(w) = pending.as_mut() {
                        w.1 = Some((pos.x, pos.y, pos.z));
                    }
                }
                Clientbound::GameEvent(e) if e.event == 13 && pending.is_some() => {
                    if let Some((dimension, Some(position), _)) = pending.take() {
                        return Ok(Some(Seen::Respawn {
                            dimension,
                            position,
                            chunks_load_start: true,
                        }));
                    }
                }
                other => {
                    let screen = crate::inventory::seen(&other);
                    let menu = screen.or_else(|| crate::menu::seen(&mut self.menu, &other));
                    if let Some(seen) = menu.or_else(|| simple(&other)) {
                        return Ok(Some(seen));
                    }
                }
            }
        }
    }

    /// Every thing seen within `time`, in order. A connection that closes after something was
    /// seen ends the wait, and the next call fails.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn seen_for(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(tokio::time::Instant::now()) {
            match self.next_seen(left).await {
                Ok(Some(s)) => out.push(s),
                Ok(None) => break,
                Err(ClientError::Net(NetError::Closed)) if !out.is_empty() => break,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}

/// A respawn being read: the world, the position once seen, and the spawn flag.
type Pending = (String, Option<(f64, f64, f64)>, bool);
