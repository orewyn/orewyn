//! `#[orewyn::moderate]`: the events that carry typed text and the lines of the
//! `orewyn:subscriptions` section.

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, LitStr, Result};

use super::command::section;

/// Each event that carries typed text, with the fields that a moderator can set. A new one
/// goes here and into `orewyn::events::TypedText`.
pub(super) const EVENTS: [(&str, &[&str]); 10] = [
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
    ("orewyn:player/custom-click", &["cancel", "reason"]),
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

/// The part of `decide` that asks the method `name` about typed text.
pub(super) fn arm(name: &syn::Ident) -> TokenStream {
    quote! {
        if let Some(d) = ::orewyn::events::moderate(ctx, event, |ctx, text| self.#name(ctx, text)) {
            return Some(d);
        }
    }
}

/// The subscriptions of the plugin, one line of JSON for each event.
pub(super) fn section_lines(plugin: &str) -> TokenStream {
    EVENTS
        .iter()
        .map(|(event, sets)| {
            let mut line =
                serde_json::json!({ "plugin": plugin, "event": event, "sets": sets }).to_string();
            line.push('\n');
            section("orewyn:subscriptions", &line)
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
