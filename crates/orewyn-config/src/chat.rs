//! The `chat-signing` key: what an instance does with the signatures of chat
//! ([ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

use serde::{Deserialize, Serialize};

/// The values of `chat-signing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatSigning {
    /// A player without a valid key cannot chat, while the instance is in
    /// online mode and Mojang's public keys can be read; otherwise as `Relay`.
    #[default]
    Require,
    /// Signatures are relayed, and players without a key can chat.
    Relay,
    /// Every line is sent unsigned, as a system message.
    Off,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::ChatSigning;
    use crate::config::Config;

    #[test]
    fn chat_signing_takes_its_three_values_and_requires_by_default() {
        for (text, signing) in [
            ("", ChatSigning::Require),
            ("chat-signing = \"require\"", ChatSigning::Require),
            ("chat-signing = \"relay\"", ChatSigning::Relay),
            ("chat-signing = \"off\"", ChatSigning::Off),
        ] {
            assert_eq!(Config::from_toml(text).unwrap().chat_signing, signing);
        }
        assert!(Config::from_toml("chat-signing = \"on\"").is_err());
    }
}
