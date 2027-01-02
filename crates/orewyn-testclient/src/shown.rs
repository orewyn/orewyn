//! What one play packet shows a client on its own: messages, titles, boss
//! bars, the sidebar, teams, particles, sounds, block effects, teleports, game modes, abilities and pings.

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::{BossEventOperation, ChatCompletionAction, ServerLink};
use crate::protocol::{Either, IdOr, Nbt, TextComponent};

use crate::tools::testclient::markup::markup;
use crate::tools::testclient::packs::PackShown;
use crate::tools::testclient::play::reason_of;
use crate::tools::testclient::seen::Seen;

mod board;

/// Whether `seen` changes the screen, which has post effects if `affected`. Each join and
/// respawn sends the list, and an empty one where there was none shows nothing.
pub(crate) const fn changes(affected: &mut bool, seen: &Seen) -> bool {
    let Seen::PostEffects(effects) = seen else {
        return true;
    };
    let had = *affected;
    *affected = !effects.is_empty();
    had || *affected
}

/// The key that the client translates, or the reason as [`markup`] writes it.
fn disconnect_reason(reason: &TextComponent) -> String {
    match reason.as_nbt() {
        Nbt::Compound(c) if c.get("translate").is_some() => reason_of(reason).unwrap_or_default(),
        _ => markup(reason),
    }
}

/// What one packet shows on its own, if anything.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a game mode ID"
)]
#[allow(clippy::too_many_lines, reason = "one arm a packet")]
pub(crate) fn simple(packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::Ping(p) => Seen::Ping(p.id),
        Clientbound::TestInstanceBlockStatus(s) => Seen::TestStatus(
            markup(&s.status),
            s.size.as_ref().map(|v| [v.x.0, v.y.0, v.z.0]),
        ),
        Clientbound::Waypoint(w) => Seen::Waypoint(Box::new(w.clone())),
        Clientbound::PostEffects(p) => {
            Seen::PostEffects(p.effects.iter().map(ToString::to_string).collect())
        }
        Clientbound::MapItemData(m) => Seen::MapData(Box::new(m.clone())),
        Clientbound::LowDiskSpaceWarning(_) => Seen::LowDiskSpace,
        Clientbound::OpenSignEditor(o) => {
            Seen::SignEditor([o.pos.x(), o.pos.y(), o.pos.z()], o.slot.0 == 1)
        }
        Clientbound::SystemChat(m) if m.overlay => Seen::ActionBar(markup(&m.content)),
        Clientbound::SystemChat(m) => Seen::Message(markup(&m.content)),
        Clientbound::SetActionBarText(a) => Seen::ActionBar(markup(&a.text)),
        Clientbound::ClearTitles(c) => Seen::TitlesCleared(c.reset_times),
        Clientbound::Disconnect(d) => Seen::Disconnected(disconnect_reason(&d.reason)),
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
        Clientbound::StoreCookie(c) => Seen::Cookie(c.key.to_string(), c.payload.to_vec()),
        Clientbound::ServerLinks(l) => Seen::ServerLinks(l.links.iter().map(link).collect()),
        Clientbound::CustomChatCompletions(c) if c.action == ChatCompletionAction::Set => {
            Seen::ChatWords(c.entries.iter().map(ToString::to_string).collect())
        }
        Clientbound::ResourcePackPush(p) => Seen::Pack(PackShown::Push {
            id: p.id,
            url: p.url.as_str().to_owned(),
            hash: p.hash.as_str().to_owned(),
            required: p.required,
            prompt: p.prompt.as_ref().map(markup),
        }),
        Clientbound::ResourcePackPop(p) => Seen::Pack(PackShown::Pop(p.id)),
        Clientbound::Transfer(t) => Seen::Transfer(t.host.as_str().to_owned(), t.port.0),
        Clientbound::CustomPayload(p) => {
            Seen::Payload(p.channel.as_str().to_owned(), p.data.to_vec())
        }
        Clientbound::BlockChangedAck(a) => Seen::BlockAck(a.sequence.0),
        Clientbound::SetCamera(c) => Seen::Camera(c.camera_id.0),
        Clientbound::GameEvent(e) if e.event == 3 => Seen::GameMode(e.param as u8),
        Clientbound::GameEvent(e) if e.event == 12 => Seen::LimitedCrafting(e.param > 0.0),
        Clientbound::GameEvent(e) if matches!(e.event, 1 | 2 | 7 | 8) => {
            Seen::Weather(e.event, e.param)
        }
        Clientbound::BossEvent(b) => boss(&b.operation)?,
        Clientbound::SetObjective(_)
        | Clientbound::SetDisplayObjective(_)
        | Clientbound::SetScore(_)
        | Clientbound::ResetScore(_)
        | Clientbound::SetPlayerTeam(_) => return board::shown(packet),
        Clientbound::LevelEvent(e) => Seen::LevelEvent(
            e.event_type,
            (e.pos.x(), e.pos.y(), e.pos.z()),
            e.data,
            e.global,
        ),
        Clientbound::Sound(_) | Clientbound::SoundEntity(_) | Clientbound::StopSound(_) => {
            return sound(packet);
        }
        Clientbound::BlockEvent(e) => {
            Seen::BlockEvent((e.pos.x(), e.pos.y(), e.pos.z()), e.b0, e.b1, e.block.0)
        }
        Clientbound::LevelParticles(p) => Seen::Particles(
            format!("{:?}", p.particle),
            (p.x, p.y, p.z),
            (p.x_dist, p.y_dist, p.z_dist),
            p.count.0,
            p.x_max_speed,
            p.override_limiter,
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

fn link(link: &ServerLink) -> (String, String) {
    let label = match &link.label {
        Either::Left(kind) => format!("{kind:?}"),
        Either::Right(text) => markup(text),
    };
    (label, link.url.as_str().to_owned())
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
/// A respawn being read: the world, the position once seen, and the spawn flag.
pub(crate) type Pending = (String, Option<Landed>, bool);
/// A position, and the yaw and pitch there.
pub(crate) type Landed = ((f64, f64, f64), (f32, f32));

/// What a packet of a sound plays or stops.
fn sound(packet: &Clientbound) -> Option<Seen> {
    Some(match packet {
        Clientbound::Sound(s) => {
            let at = |v: i32| f64::from(v) / 8.0;
            let at = (at(s.x), at(s.y), at(s.z));
            match &s.sound {
                &IdOr::Id(id) => Seen::Sound(id, at, s.volume, s.pitch, s.source),
                IdOr::Inline(e) => Seen::PlayedSound {
                    name: e.location.to_string(),
                    category: format!("{:?}", s.source),
                    at,
                    volume: s.volume,
                    pitch: s.pitch,
                    seed: s.seed,
                },
            }
        }
        Clientbound::SoundEntity(s) => {
            let IdOr::Inline(e) = &s.sound else {
                return None;
            };
            Seen::EntitySound {
                name: e.location.to_string(),
                category: format!("{:?}", s.source),
                entity: s.entity.0,
                volume: s.volume,
                pitch: s.pitch,
                seed: s.seed,
            }
        }
        Clientbound::StopSound(s) => Seen::SoundStopped(
            s.name.as_ref().map(ToString::to_string),
            s.source.map(|c| format!("{c:?}")),
        ),
        _ => return None,
    })
}
