//! The end of a `fetch`: the chunks reach the reads, and the answer reaches the copy.

use crate::model::HostReply;
use crate::plugin::logs::{self, Quote};
use orewyn_shared::world::ChunkPos;

use crate::kernel::tick::State;
use crate::kernel::worlds::Fetch;

/// The sender of the answer.
const SENDER: &str = "host:blocks";

impl State {
    pub(crate) fn fetch_chunks(&mut self, fetch: Fetch) {
        let at: Vec<ChunkPos> = fetch
            .columns
            .iter()
            .map(|&[x, z]| ChunkPos { x, z })
            .collect();
        let found = match self.chunks.get(&fetch.world) {
            Some(chunks) => chunks.read_stored(&self.pool, &at),
            None => Err(format!("no world `{}`", fetch.world)),
        };
        let bytes = match found {
            Ok(found) => {
                let mut bytes = vec![0];
                bytes.extend(found.iter().map(|c| u8::from(c.is_some())));
                self.worlds
                    .publish_fetched(&fetch.world, found.into_iter().flatten());
                bytes
            }
            Err(why) => {
                if logs::admits(&fetch.plugin, Quote::Refusal) {
                    tracing::warn!(
                        plugin.id = %fetch.plugin,
                        minecraft.world.id = %logs::cut(&fetch.world),
                        exception.message = %logs::cut(&why),
                        "a fetch failed"
                    );
                }
                [&[1], why.as_bytes()].concat()
            }
        };
        self.host_reply(
            SENDER,
            HostReply {
                plugin: fetch.plugin,
                ticket: fetch.ticket,
                bytes,
            },
        );
    }
}
