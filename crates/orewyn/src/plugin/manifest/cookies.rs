//! The `cookies` list of a manifest, and the rule for the name of a cookie.

use super::Manifest;
use crate::model::is_identifier;
use crate::plugin::error::ManifestError;

/// The most cookies one plugin reads: each is a round trip at every login.
const MAX_COOKIES: usize = 8;

/// The event whose body carries the cookies.
const LOGIN: &str = "orewyn:player/login";

/// Checks the `cookies` of one plugin.
pub(super) fn check(manifest: &Manifest) -> Result<(), ManifestError> {
    let invalid = |reason: String| {
        Err(ManifestError::Invalid {
            plugin: manifest.id.to_string(),
            reason,
        })
    };
    let cookies = &manifest.cookies;
    if cookies.len() > MAX_COOKIES {
        return invalid(format!("`cookies` lists at most {MAX_COOKIES} names"));
    }
    if let Some(name) = cookies.iter().find(|n| !is_identifier(n)) {
        return invalid(format!("the cookie `{name}` is not a `namespace:path`"));
    }
    if !cookies.is_empty() && !manifest.events.contains_key(LOGIN) {
        return invalid(format!("`cookies` needs a subscription to `{LOGIN}`"));
    }
    Ok(())
}
