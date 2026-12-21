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
/// The admin adds more with the setting `markers`.
///
/// ponytail: substring matching only. Upgrade path: translation-key probes
/// once signs exist (0.2.1), which catch clients that spoof the brand.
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

/// Which findings kick; the admin sets them in the plugin's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools, reason = "one switch for each finding")]
pub struct Policy {
    /// `kick-cheat-clients`, default true.
    pub cheat_client: bool,
    /// `kick-spoofed`, default false: privacy mods spoof the brand too.
    pub spoof: bool,
    /// `kick-no-brand`, default false.
    pub no_brand: bool,
    /// `kick-bad-settings`, default false.
    pub bad_settings: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            cheat_client: true,
            spoof: false,
            no_brand: false,
            bad_settings: false,
        }
    }
}

impl Finding {
    /// Whether this finding ends the connection under `policy`. The others
    /// are logged.
    #[must_use]
    pub const fn kicks(&self, policy: &Policy) -> bool {
        match self {
            Self::CheatClient(_) => policy.cheat_client,
            Self::Spoof(_) => policy.spoof,
            Self::NoBrand => policy.no_brand,
            Self::BadSettings(_) => policy.bad_settings,
        }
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

/// The first marker of [`CHEAT_MARKERS`] or `extra` that `text` contains.
fn marker(text: &str, extra: &[String]) -> Option<String> {
    CHEAT_MARKERS
        .iter()
        .map(|m| (*m).to_string())
        .chain(extra.iter().map(|m| m.trim().to_ascii_lowercase()))
        .find(|m| !m.is_empty() && text.contains(m.as_str()))
}

/// The first thing the client gives away, worst first. `extra` holds the
/// admin's own markers.
#[must_use]
pub fn judge(hello: Hello<'_>, extra: &[String]) -> Option<Finding> {
    let brand = hello.brand.to_ascii_lowercase();
    if let Some(m) = marker(&brand, extra) {
        return Some(Finding::CheatClient(m));
    }
    for channel in hello.channels {
        let namespace = channel.split(':').next().unwrap_or("").to_ascii_lowercase();
        if let Some(m) = marker(&namespace, extra) {
            return Some(Finding::CheatClient(m));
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

    fn judge_(h: Hello<'_>) -> Option<Finding> {
        judge(h, &[])
    }

    #[test]
    fn an_admin_marker_is_a_cheat_client() {
        let extra = names(&[" MyHack "]);
        assert_eq!(
            judge(hello("myhack 2.0", &[]), &extra),
            Some(Finding::CheatClient("myhack".into()))
        );
        assert_eq!(judge(hello("vanilla", &[]), &names(&[""])), None);
    }

    #[test]
    fn the_policy_decides_what_kicks() {
        let strict = Policy {
            spoof: true,
            ..Policy::default()
        };
        assert!(Finding::Spoof(String::new()).kicks(&strict));
        let lenient = Policy {
            cheat_client: false,
            ..Policy::default()
        };
        assert!(!Finding::CheatClient(String::new()).kicks(&lenient));
    }

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn vanilla_and_fabric_clients_pass() {
        assert_eq!(judge_(hello("vanilla", &[])), None);
        let fabric = names(&[
            "fabric:registry/sync",
            "fabric-screen-handler-api-v1:open_screen",
        ]);
        assert_eq!(judge_(hello("fabric", &fabric)), None);
    }

    #[test]
    fn a_cheat_brand_or_channel_is_a_cheat_client() {
        assert_eq!(
            judge_(hello("Meteor Client", &[])),
            Some(Finding::CheatClient("meteor".into()))
        );
        let channels = names(&["liquidbounce:hello"]);
        assert_eq!(
            judge_(hello("fabric", &channels)),
            Some(Finding::CheatClient("liquidbounce".into()))
        );
        assert!(Finding::CheatClient(String::new()).kicks(&Policy::default()));
    }

    #[test]
    fn a_vanilla_brand_with_loader_channels_is_a_spoof_and_is_not_kicked() {
        let channels = names(&["fabric-networking-api-v1:early_registration"]);
        let found = judge_(hello("vanilla", &channels));
        assert_eq!(found, Some(Finding::Spoof(channels[0].clone())));
        assert!(!found.is_some_and(|f| f.kicks(&Policy::default())));
    }

    #[test]
    fn no_brand_and_impossible_settings_are_found() {
        assert_eq!(judge_(hello("", &[])), Some(Finding::NoBrand));
        let mut h = hello("vanilla", &[]);
        h.view_distance = 0;
        assert!(matches!(judge_(h), Some(Finding::BadSettings(_))));
        let none: Vec<String> = Vec::new();
        let mut h = hello("vanilla", &none);
        h.locale = "";
        assert!(matches!(judge_(h), Some(Finding::BadSettings("locale"))));
    }
}
