//! What a client says about itself, and what that gives away.
//!
//! Many cheat clients still name themselves: in the `minecraft:brand` they
//! send, or in the namespaces of the channels they register. Anti-cheat
//! plugins such as `ClientShield`, Paragon and `AntiSpoof` match both against
//! lists of known clients, and flag a client that says `vanilla` but
//! registers mod-loader channels. The lists here are written from their
//! public descriptions. A brand is easy to fake, so a clean client proves
//! nothing; this check only catches the clients that do not hide.

use alloc::string::{String, ToString};

/// Names that known cheat clients put in their brand or channel namespaces.
///
/// ponytail: a fixed list. Upgrade path: an admin list in the plugin's
/// settings (0.0.10), and translation-key probes once signs exist (0.2.1).
pub const CHEAT_MARKERS: [&str; 12] = [
    "meteor",
    "liquidbounce",
    "wurst",
    "aristois",
    "thunderhack",
    "rusherhack",
    "bleachhack",
    "kamiblue",
    "futureclient",
    "konas",
    "phobos",
    "inertia",
];

/// Channel namespaces that only a mod loader registers.
const LOADER_NAMESPACES: [&str; 5] = ["fabric", "forge", "neoforge", "quilt", "fml"];

/// What a client gave away.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Finding {
    /// The brand or a channel names a known cheat client: kick.
    CheatClient(String),
    /// The brand says `vanilla`, but this mod-loader channel is registered.
    Spoof(String),
    /// No brand at all: the vanilla client always sends one.
    NoBrand,
    /// A setting that the vanilla client never sends.
    BadSettings(&'static str),
}

impl Finding {
    /// Whether this finding ends the connection. The others are logged:
    /// a spoofed brand is common among privacy mods.
    #[must_use]
    pub const fn kicks(&self) -> bool {
        matches!(self, Self::CheatClient(_))
    }
}

/// What the check reads of a client.
#[derive(Debug, Clone, Copy)]
pub struct Hello<'a> {
    /// The brand.
    pub brand: &'a str,
    /// The registered channels, `namespace:path`.
    pub channels: &'a [String],
    /// The view distance in chunks.
    pub view_distance: u8,
    /// The language.
    pub locale: &'a str,
}

/// The first thing the client gives away, worst first.
#[must_use]
pub fn judge(hello: Hello<'_>) -> Option<Finding> {
    let brand = hello.brand.to_ascii_lowercase();
    if let Some(m) = CHEAT_MARKERS.iter().find(|m| brand.contains(**m)) {
        return Some(Finding::CheatClient((*m).to_string()));
    }
    for channel in hello.channels {
        let namespace = channel.split(':').next().unwrap_or("").to_ascii_lowercase();
        if let Some(m) = CHEAT_MARKERS.iter().find(|m| namespace.contains(**m)) {
            return Some(Finding::CheatClient((*m).to_string()));
        }
        let loader = LOADER_NAMESPACES
            .iter()
            .any(|l| namespace == *l || namespace.starts_with(&alloc::format!("{l}-")));
        if brand == "vanilla" && loader {
            return Some(Finding::Spoof(channel.clone()));
        }
    }
    if brand.is_empty() {
        return Some(Finding::NoBrand);
    }
    if hello.view_distance < 2 {
        return Some(Finding::BadSettings("view distance below 2"));
    }
    if hello.locale.is_empty() || hello.locale.len() > 16 {
        return Some(Finding::BadSettings("locale"));
    }
    None
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;

    fn hello<'a>(brand: &'a str, channels: &'a [String]) -> Hello<'a> {
        Hello {
            brand,
            channels,
            view_distance: 10,
            locale: "en_us",
        }
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn vanilla_and_fabric_clients_pass() {
        assert_eq!(judge(hello("vanilla", &[])), None);
        let fabric = names(&[
            "fabric:registry/sync",
            "fabric-screen-handler-api-v1:open_screen",
        ]);
        assert_eq!(judge(hello("fabric", &fabric)), None);
    }

    #[test]
    fn a_cheat_brand_or_channel_is_a_cheat_client() {
        assert_eq!(
            judge(hello("Meteor Client", &[])),
            Some(Finding::CheatClient("meteor".into()))
        );
        let channels = names(&["liquidbounce:hello"]);
        assert_eq!(
            judge(hello("fabric", &channels)),
            Some(Finding::CheatClient("liquidbounce".into()))
        );
        assert!(Finding::CheatClient(String::new()).kicks());
    }

    #[test]
    fn a_vanilla_brand_with_loader_channels_is_a_spoof_and_is_not_kicked() {
        let channels = names(&["fabric-networking-api-v1:early_registration"]);
        let found = judge(hello("vanilla", &channels));
        assert_eq!(found, Some(Finding::Spoof(channels[0].clone())));
        assert!(!found.is_some_and(|f| f.kicks()));
    }

    #[test]
    fn no_brand_and_impossible_settings_are_found() {
        assert_eq!(judge(hello("", &[])), Some(Finding::NoBrand));
        let mut h = hello("vanilla", &[]);
        h.view_distance = 0;
        assert!(matches!(judge(h), Some(Finding::BadSettings(_))));
        let none: Vec<String> = Vec::new();
        let mut h = hello("vanilla", &none);
        h.locale = "";
        assert!(matches!(judge(h), Some(Finding::BadSettings("locale"))));
    }
}
