//! `#[orewyn::moderate]`: the events that carry typed text and the lines of the
//! `orewyn:subscriptions` section.

use proc_macro2::{Literal, TokenStream};
use quote::quote;
use syn::{Error, LitStr, Result};

/// Each event that carries typed text, with the fields that a moderator may set. A new one
/// goes here and into `orewyn::events::TypedText`.
pub(super) const EVENTS: [(&str, &[&str]); 9] = [
    ("orewyn:player/chat", &["cancel", "reason", "message"]),
    ("orewyn:player/command", &["cancel", "reason"]),
    ("orewyn:player/edit-sign", &["cancel", "reason", "lines"]),
    (
        "orewyn:player/edit-book",
        &["cancel", "reason", "pages", "title"],
    ),
    ("orewyn:player/rename-item", &["cancel", "reason", "name"]),
    ("orewyn:player/creative-text", &["cancel", "reason"]),
    ("orewyn:player/menu-text", &["cancel", "reason"]),
    ("orewyn:player/dialog-answer", &["cancel", "reason"]),
    ("orewyn:player/sign-answer", &["cancel", "reason"]),
];

/// The error of an `on` handler for an event that `moderate` handles.
pub(super) fn taken(event: &LitStr) -> Result<()> {
    if EVENTS.iter().all(|(e, _)| *e != event.value()) {
        return Ok(());
    }
    Err(Error::new(
        event.span(),
        "`#[orewyn::moderate]` already handles this event; use one of the two",
    ))
}

/// The subscriptions of the plugin, one line of JSON for each event.
pub(super) fn section_lines(plugin: &str) -> TokenStream {
    EVENTS
        .iter()
        .map(|(event, sets)| {
            let mut line =
                serde_json::json!({ "plugin": plugin, "event": event, "sets": sets }).to_string();
            line.push('\n');
            let len = line.len();
            let bytes = Literal::byte_string(line.as_bytes());
            quote! {
                // Only a plugin component has the section; a native test build has not.
                #[cfg(target_arch = "wasm32")]
                const _: () = {
                    #[used]
                    #[unsafe(link_section = "orewyn:subscriptions")]
                    static SUBSCRIPTION: [u8; #len] = *#bytes;
                };
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::EVENTS;

    #[test]
    fn the_sdk_reads_the_text_of_every_event() {
        let sdk = include_str!("../../../orewyn-sdk/src/events/typed_text.rs");
        for (event, _) in EVENTS {
            assert!(sdk.contains(&format!("`{event}`")), "no kind for {event}");
        }
    }
}
