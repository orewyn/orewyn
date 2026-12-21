//! What one play packet shows a client on its own: messages, titles, boss
//! bars, teleports, game modes and abilities.

use loam_protocol::generated::play::Clientbound;
use loam_protocol::generated::types::BossEventOperation;

use crate::markup::markup;
use crate::world::Seen;

/// What one packet shows on its own, if anything.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a game mode ID"
)]
pub(crate) fn simple(packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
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
        Clientbound::GameEvent(e) if e.event == 3 => Seen::GameMode(e.param as u8),
        Clientbound::BossEvent(b) => boss(&b.operation)?,
        Clientbound::PlayerAbilities(a) => Seen::Abilities {
            may_fly: a.flags.can_fly,
            flying: a.flags.flying,
            instabuild: a.flags.instabuild,
            fly_speed: a.flying_speed,
        },
        _ => return None,
    })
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
