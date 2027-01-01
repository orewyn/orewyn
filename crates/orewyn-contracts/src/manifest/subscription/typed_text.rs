//! The subscriptions that the code of a plugin declares: `#[orewyn::moderate]` leaves one
//! line for each event that carries typed text
//! ([ADR-3526](../../../../../docs/adr/ADR-3526-one-handler-moderates-every-typed-text.md)).

use serde::Deserialize;

use crate::plugin::error::ManifestError;
use crate::plugin::manifest::{Manifest, check};

/// One line of the `orewyn:subscriptions` section: an event whose answer the plugin's code
/// gives, and the fields that it may set.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeSubscription {
    pub plugin: String,
    event: String,
    sets: Vec<String>,
}

/// Adds the subscription to the manifest, or to what it says about the event already. It is
/// always a required check (`closed = true`), and is checked as one of the manifest is.
pub fn subscribe(m: &mut Manifest, line: &CodeSubscription) -> Result<(), ManifestError> {
    let sub = m.events.entry(line.event.clone()).or_default();
    sub.closed = true;
    let new = |f: &&String| !sub.sets.contains(f);
    let added: Vec<String> = line.sets.iter().filter(new).cloned().collect();
    sub.sets.extend(added);
    let id = m.id.to_string();
    check::events(m, &|reason| ManifestError::Invalid {
        plugin: id.clone(),
        reason,
    })
}
