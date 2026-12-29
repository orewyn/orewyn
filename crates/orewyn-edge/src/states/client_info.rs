//! What the client says about itself: its brand, its registered channels
//! and its settings
//! ([ADR-0091](../../../../docs/adr/ADR-0091-client-information-and-latency.md)).

use std::sync::Arc;

use crate::model::{ClientChange, ClientInfo};
use crate::protocol::generated::types::{
    ChatVisibility, ClientOptions, HumanoidArm, ParticleStatus, PlayerCommandKind,
};
use crate::protocol::{BoundedString, Identifier, read_str};

/// The most channels kept from `minecraft:register`, so a client cannot grow the list without end.
const MAX_CHANNELS: usize = 128;

/// The longest channel name that is kept, in bytes
/// ([ADR-0608](../../../../docs/adr/ADR-0608-registered-channels-are-bounded.md)).
const MAX_CHANNEL_BYTES: usize = 128;

/// Copies the client's settings.
pub(crate) fn options(info: &mut ClientInfo, o: &ClientOptions) {
    o.language.as_str().clone_into(&mut info.locale);
    info.view_distance = u8::try_from(o.view_distance).unwrap_or(0);
    match o.chat_visibility {
        ChatVisibility::Full => "full",
        ChatVisibility::System => "system",
        ChatVisibility::Hidden => "hidden",
    }
    .clone_into(&mut info.chat_mode);
    info.chat_colors = o.chat_colors;
    info.skin_parts = o.model_customisation;
    match o.main_hand {
        HumanoidArm::Left => "left",
        HumanoidArm::Right => "right",
    }
    .clone_into(&mut info.main_hand);
    info.text_filtering = o.text_filtering;
    info.allows_listing = o.allows_listing;
    match o.particle_status {
        ParticleStatus::All => "all",
        ParticleStatus::Decreased => "decreased",
        ParticleStatus::Minimal => "minimal",
    }
    .clone_into(&mut info.particles);
}

/// The settings of `info` as the client sends them, or `None` when it sent
/// none.
pub(crate) fn wire(info: &ClientInfo) -> Option<ClientOptions> {
    if info.locale.is_empty() {
        return None;
    }
    Some(ClientOptions {
        language: BoundedString::truncated(&info.locale),
        view_distance: i8::try_from(info.view_distance).unwrap_or(i8::MAX),
        chat_visibility: match info.chat_mode.as_str() {
            "system" => ChatVisibility::System,
            "hidden" => ChatVisibility::Hidden,
            _ => ChatVisibility::Full,
        },
        chat_colors: info.chat_colors,
        model_customisation: info.skin_parts,
        main_hand: match info.main_hand.as_str() {
            "left" => HumanoidArm::Left,
            _ => HumanoidArm::Right,
        },
        text_filtering: info.text_filtering,
        allows_listing: info.allows_listing,
        particle_status: match info.particles.as_str() {
            "decreased" => ParticleStatus::Decreased,
            "minimal" => ParticleStatus::Minimal,
            _ => ParticleStatus::All,
        },
    })
}

/// What a player command says about the client's body, if anything.
pub(crate) fn command(kind: PlayerCommandKind, data: i32) -> Option<ClientChange> {
    match kind {
        PlayerCommandKind::StartSprinting => Some(ClientChange::Sprinting(true)),
        PlayerCommandKind::StopSprinting => Some(ClientChange::Sprinting(false)),
        PlayerCommandKind::StopSleeping => Some(ClientChange::LeftBed),
        PlayerCommandKind::StartFallFlying => Some(ClientChange::Gliding),
        PlayerCommandKind::OpenInventory => Some(ClientChange::VehicleInventory),
        PlayerCommandKind::StartRidingJump => {
            let charged = u8::try_from(data.clamp(0, 100)).unwrap_or_default();
            Some(ClientChange::RidingJump(charged))
        }
        PlayerCommandKind::StopRidingJump => None,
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
        "minecraft:register" => register(info, data),
        _ => {}
    }
}

/// Adds the channels of a `minecraft:register` payload that are valid
/// identifiers of a bounded length.
fn register(info: &mut ClientInfo, data: &[u8]) {
    let names = data
        .split(|b| *b == 0)
        .filter(|n| n.len() <= MAX_CHANNEL_BYTES)
        .filter_map(|n| std::str::from_utf8(n).ok())
        .filter(|n| !n.is_empty() && Identifier::new(n).is_ok());
    let channels = Arc::make_mut(&mut info.channels);
    for name in names {
        if channels.len() >= MAX_CHANNELS {
            break;
        }
        if !channels.iter().any(|c| c == name) {
            channels.push(name.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_of_a_client_are_written_as_they_were_read() {
        assert!(wire(&ClientInfo::default()).is_none());
        let mut info = ClientInfo::default();
        for (chat, hand, particles) in [("system", "left", "minimal"), ("hidden", "right", "all")] {
            "de_de".clone_into(&mut info.locale);
            info.view_distance = 12;
            chat.clone_into(&mut info.chat_mode);
            hand.clone_into(&mut info.main_hand);
            particles.clone_into(&mut info.particles);
            info.skin_parts = 0x55;
            info.allows_listing = true;
            let mut read = ClientInfo::default();
            if let Some(sent) = wire(&info) {
                options(&mut read, &sent);
            }
            assert_eq!(read, info);
        }
    }
}
