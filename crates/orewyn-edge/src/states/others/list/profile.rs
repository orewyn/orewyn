//! The profile that a new entry carries.

use crate::model::TabListing;
use crate::net::auth::session::{Profile, ProfileProperty};

/// `profile` with the nickname and the skin that `entry` shows in place of its own.
pub(super) fn shown(mut profile: Profile, entry: &TabListing) -> Profile {
    if let Some(nick) = &entry.nick {
        profile.name.clone_from(nick);
    }
    if let Some(skin) = &entry.skin {
        profile.properties.retain(|p| p.name != "textures");
        profile.properties.push(ProfileProperty {
            name: "textures".into(),
            value: skin.value.clone(),
            signature: Some(skin.signature.clone()),
        });
    }
    profile
}
