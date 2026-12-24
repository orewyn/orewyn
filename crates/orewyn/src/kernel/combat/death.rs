//! What vanilla says when a player dies.

use crate::model::DeathMessage;

use super::source::DamageType;

/// The message of a death by `kind`, with the player who dealt the last blow if one did.
///
/// `ponytail:` no kill credit (`death.attack.*.player`), no fall variants (`death.fell.*`)
/// and no named weapon (`death.attack.*.item`). Upgrade paths: the first two with the
/// environment damage of issue 197, the last with the item components of issue 578.
#[must_use]
pub fn death_message(kind: &DamageType, victim: String, killer: Option<String>) -> DeathMessage {
    // Vanilla's "intentional game design", whoever clicked.
    // ponytail: the link does not open the bug report. Upgrade path: its click event.
    if kind.message_id == "badRespawnPoint" {
        return DeathMessage {
            key: "death.attack.badRespawnPoint.message".to_owned(),
            args: vec![victim],
            link: Some("death.attack.badRespawnPoint.link".to_owned()),
        };
    }
    DeathMessage {
        key: format!("death.attack.{}", kind.message_id),
        args: std::iter::once(victim).chain(killer).collect(),
        link: None,
    }
}
