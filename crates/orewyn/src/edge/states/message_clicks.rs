//! The plugin clicks that a client can still use
//! ([ADR i0510](../../../../../docs/adr/i0510-message-clicks.md)). The client
//! gets only a number; what it stands for stays here, for this connection.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::model::{MessageClick, PluginClick, Text};
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::{Nbt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world;

/// The ID of the custom click action.
pub(crate) const CLICK_ID: &str = "orewyn:message";
/// The key of the number in the payload.
pub(crate) const CLICK_TOKEN: &str = "orewyn:token";
/// The most clicks that a client holds; the oldest goes first.
const MAX_OFFERS: usize = 256;

#[derive(Debug)]
struct Offer {
    click: MessageClick,
    uses: u16,
    until: Instant,
}

/// The offers of one connection, by number.
#[derive(Debug, Default)]
pub(crate) struct MessageClicks {
    last: i64,
    offers: BTreeMap<i64, Offer>,
}

impl MessageClicks {
    /// Sends a system message and offers the plugin clicks in it.
    pub(crate) async fn send(
        &mut self,
        io: &mut Io<marker::Play>,
        mut text: Text,
    ) -> Result<(), EdgeError> {
        self.offer(&mut text, Instant::now());
        world::message(io, &text).await
    }

    /// Gives each plugin click of the message a number. Equal clicks, as on the
    /// spans of one button, share one, so they share their uses.
    fn offer(&mut self, text: &mut Text, now: Instant) {
        let mut seen: Vec<PluginClick> = Vec::new();
        text.each_plugin_click(&mut |click| {
            click.token = 0;
            if click.plugin.is_empty() {
                return;
            }
            if let Some(same) = seen.iter().find(|s| {
                (s.id, &s.data, s.uses, s.millis)
                    == (click.id, &click.data, click.uses, click.millis)
            }) {
                click.token = same.token;
                return;
            }
            self.offers.retain(|_, o| o.until > now);
            while self.offers.len() >= MAX_OFFERS {
                self.offers.pop_first();
            }
            self.last += 1;
            click.token = self.last;
            let offer = Offer {
                click: MessageClick {
                    plugin: click.plugin.clone(),
                    id: click.id,
                    data: click.data.clone(),
                },
                uses: click.uses,
                until: now + Duration::from_millis(click.millis.into()),
            };
            self.offers.insert(self.last, offer);
            seen.push(click.clone());
        });
    }

    /// The click that the client used, if it was offered and is still good.
    pub(crate) fn clicked(
        &mut self,
        action: &CustomClickAction,
        now: Instant,
    ) -> Option<MessageClick> {
        if action.id.as_str() != CLICK_ID {
            return None;
        }
        let payload = action.payload.0.0.as_ref()?.as_compound()?;
        let Nbt::Long(token) = payload.get(CLICK_TOKEN)? else {
            return None;
        };
        let offer = self.offers.get_mut(token)?;
        let click = (offer.until > now).then(|| offer.click.clone());
        offer.uses -= 1;
        if offer.uses == 0 || click.is_none() {
            self.offers.remove(token);
        }
        click
    }
}

#[cfg(test)]
mod tests;
