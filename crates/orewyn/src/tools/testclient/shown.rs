//! What one play packet shows a client on its own: messages, titles, boss
//! bars, the sidebar, teams, particles, sounds, block effects, teleports, game modes, abilities and pings.

use std::time::Duration;

use crate::net::NetError;
use crate::protocol::IdOr;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::clientbound::SetPlayerTeam;
use crate::protocol::generated::types::{BossEventOperation, ObjectiveChange, TeamChange};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::markup::markup;
use crate::tools::testclient::world::Seen;

/// What one packet shows on its own, if anything.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a game mode ID"
)]
pub(crate) fn simple(packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::Ping(p) => Seen::Ping(p.id),
        Clientbound::LowDiskSpaceWarning(_) => Seen::LowDiskSpace,
        Clientbound::Waypoint(w) => Seen::Waypoint(Box::new(w.clone())),
        Clientbound::SystemChat(m) => Seen::Message(markup(&m.content)),
        Clientbound::SetActionBarText(a) => Seen::ActionBar(markup(&a.text)),
        Clientbound::Disconnect(d) => {
            Seen::Disconnected(d.reason.plain_text().unwrap_or_default().to_owned())
        }
        Clientbound::PlayerPosition(p) => {
            let pos = &p.change.position;
            Seen::Teleport {
                id: p.id.0,
                position: (pos.x, pos.y, pos.z),
                rotation: (p.change.y_rot, p.change.x_rot),
            }
        }
        Clientbound::CommandSuggestions(s) => Seen::Suggestions(
            s.start.0,
            s.length.0,
            s.suggestions
                .iter()
                .map(|e| e.text.as_str().to_owned())
                .collect(),
        ),
        Clientbound::CustomPayload(p) => {
            Seen::Payload(p.channel.as_str().to_owned(), p.data.to_vec())
        }
        Clientbound::BlockChangedAck(a) => Seen::BlockAck(a.sequence.0),
        Clientbound::GameEvent(e) if e.event == 3 => Seen::GameMode(e.param as u8),
        Clientbound::BossEvent(b) => boss(&b.operation)?,
        Clientbound::SetObjective(o) => match &o.change {
            ObjectiveChange::Add { display } | ObjectiveChange::Change { display } => {
                Seen::Sidebar(markup(&display.display_name))
            }
            ObjectiveChange::Remove => Seen::SidebarRemoved,
        },
        Clientbound::SetScore(s) => {
            let text = s.display.as_ref().map(markup).unwrap_or_default();
            Seen::SidebarLine(text, s.score.0)
        }
        Clientbound::ResetScore(_) => Seen::SidebarLineRemoved,
        Clientbound::SetPlayerTeam(t) => team(t),
        Clientbound::LevelEvent(e) => Seen::LevelEvent(
            e.event_type,
            (e.pos.x(), e.pos.y(), e.pos.z()),
            e.data,
            e.global,
        ),
        Clientbound::Sound(s) => {
            let IdOr::Id(id) = s.sound else {
                return None;
            };
            let at = |v: i32| f64::from(v) / 8.0;
            Seen::Sound(id, (at(s.x), at(s.y), at(s.z)), s.volume, s.pitch, s.source)
        }
        Clientbound::BlockEvent(e) => {
            Seen::BlockEvent((e.pos.x(), e.pos.y(), e.pos.z()), e.b0, e.b1, e.block.0)
        }
        Clientbound::LevelParticles(p) => Seen::Particles(
            format!("{:?}", p.particle),
            (p.x, p.y, p.z),
            (p.x_dist, p.y_dist, p.z_dist),
            p.count.0,
        ),
        Clientbound::PlayerAbilities(a) => Seen::Abilities {
            may_fly: a.flags.can_fly,
            flying: a.flags.flying,
            instabuild: a.flags.instabuild,
            fly_speed: a.flying_speed,
        },
        _ => return None,
    })
}

fn team(t: &SetPlayerTeam) -> Seen {
    let name = t.name.as_str().to_owned();
    let names = |p: &[_]| {
        p.iter()
            .map(|n: &crate::protocol::BoundedString<32_767>| n.as_str().to_owned())
            .collect()
    };
    match &t.change {
        TeamChange::Add {
            parameters,
            players,
        } => Seen::Team {
            name,
            prefix: markup(&parameters.prefix),
            suffix: markup(&parameters.suffix),
            color: parameters.color.as_ref().map(|c| format!("{c:?}")),
            members: names(players),
        },
        TeamChange::Change { parameters } => Seen::Team {
            name,
            prefix: markup(&parameters.prefix),
            suffix: markup(&parameters.suffix),
            color: parameters.color.as_ref().map(|c| format!("{c:?}")),
            members: Vec::new(),
        },
        TeamChange::Join { players } => Seen::TeamJoined(name, names(players)),
        TeamChange::Leave { players } => Seen::TeamLeft(name, names(players)),
        TeamChange::Remove => Seen::TeamRemoved(name),
    }
}

fn boss(op: &BossEventOperation) -> Option<Seen> {
    Some(match op {
        BossEventOperation::Add {
            name,
            progress,
            color,
            ..
        } => Seen::BossBar {
            name: markup(name),
            progress: *progress,
            color: format!("{color:?}"),
        },
        BossEventOperation::UpdateName { name } => Seen::BossBarName(markup(name)),
        BossEventOperation::UpdateProgress { progress } => Seen::BossBarProgress(*progress),
        BossEventOperation::Remove => Seen::BossBarRemoved,
        _ => return None,
    })
}

impl TestClient {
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
pub(crate) type Pending = (String, Option<(f64, f64, f64)>, bool);
