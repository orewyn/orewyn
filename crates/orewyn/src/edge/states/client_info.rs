//! What the client says about itself: its brand, its registered channels
//! and its settings
//! ([ADR 0114](../../../../docs/adr/0114-client-information-and-latency.md)).

use crate::model::{ClientChange, ClientInfo};
use crate::protocol::generated::types::{
    ChatVisibility, ClientOptions, HumanoidArm, ParticleStatus, PlayerCommandKind,
};
use crate::protocol::read_str;

/// The most channels kept from `minecraft:register`, so a client cannot grow the list without end.
const MAX_CHANNELS: usize = 128;

/// Copies the client's settings.
pub(crate) fn options(info: &mut ClientInfo, o: &ClientOptions) {
    o.language.as_str().clone_into(&mut info.locale);
    info.view_distance = u8::try_from(o.view_distance).unwrap_or(0);
    match o.chat_visibility {
        ChatVisibility::Full => "full",
        ChatVisibility::System => "system",
        ChatVisibility::Hidden => "hidden",
        _ => "unknown",
    }
    .clone_into(&mut info.chat_mode);
    info.chat_colors = o.chat_colors;
    info.skin_parts = o.model_customisation;
    match o.main_hand {
        HumanoidArm::Left => "left",
        HumanoidArm::Right => "right",
        _ => "unknown",
    }
    .clone_into(&mut info.main_hand);
    info.text_filtering = o.text_filtering;
    info.allows_listing = o.allows_listing;
    match o.particle_status {
        ParticleStatus::All => "all",
        ParticleStatus::Decreased => "decreased",
        ParticleStatus::Minimal => "minimal",
        _ => "unknown",
    }
    .clone_into(&mut info.particles);
}

/// What a player command says about the client's body, if anything.
pub(crate) fn command(kind: PlayerCommandKind) -> Option<ClientChange> {
    match kind {
        PlayerCommandKind::StartSprinting => Some(ClientChange::Sprinting(true)),
        PlayerCommandKind::StopSprinting => Some(ClientChange::Sprinting(false)),
        PlayerCommandKind::StartFallFlying => Some(ClientChange::Gliding),
        _ => None,
    }
}

/// Reads a custom payload that says something about the client: the brand,
/// or channels to register. Other channels are ignored.
pub(crate) fn payload(info: &mut ClientInfo, channel: &str, data: &[u8]) {
    match channel {
        "minecraft:brand" => {
            let mut d = data;
            info.brand = read_str(&mut d, 256).unwrap_or_default();
        }
        "minecraft:register" => {
            for name in data.split(|b| *b == 0).filter(|n| !n.is_empty()) {
                if info.channels.len() >= MAX_CHANNELS {
                    break;
                }
                let name = String::from_utf8_lossy(name).into_owned();
                if !info.channels.contains(&name) {
                    info.channels.push(name);
                }
            }
        }
        _ => {}
    }
}
