//! What a player reads at a position: the block, or the block entity, that its client holds.

use crate::tools::harness::client::{Seen2, Shared, push};
use crate::tools::harness::describe::block_text;
use crate::tools::testclient::TestClient;
use crate::tools::testclient::protocol::snbt;

/// What a look at a position reads.
#[derive(Debug, Clone, Copy)]
pub enum Look {
    Block,
    /// The block entity there.
    Entity,
}

impl Look {
    const fn kind(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::Entity => "block-entity",
        }
    }
}

/// A look that waits for its chunk: the step it was asked in, the position and what it reads.
pub type Pending = (u64, (i32, i32, i32), Look);

/// What the client holds of `look` at a position, or `None` until it has the chunk.
fn seen_at(
    client: &TestClient,
    shared: &Shared,
    (x, y, z): (i32, i32, i32),
    look: Look,
) -> Option<String> {
    let id = client.block_at(x, y, z)?;
    Some(match look {
        Look::Block => block_text(&shared.blocks, id),
        Look::Entity => match client.block_entity_at(x, y, z) {
            Some((kind, data)) => {
                let kind = shared.block_entities.get(&kind);
                let kind = kind.map_or("unknown", String::as_str);
                match data {
                    Some(data) => format!("{kind} {}", snbt::write(&data)),
                    None => kind.to_owned(),
                }
            }
            None => "none".to_owned(),
        },
    })
}

pub fn observe(client: &TestClient, shared: &Shared, name: &str, pending: &mut Vec<Pending>) {
    pending.retain(|&(step, at, look)| {
        let Some(seen) = seen_at(client, shared, at, look) else {
            return true;
        };
        let (x, y, z) = at;
        let value = format!("{x},{y},{z} {seen}");
        push(&shared.log, step, name, look.kind(), value);
        false
    });
}

/// Files the looks whose chunk never came.
pub fn give_up(log: &Seen2, name: &str, pending: Vec<Pending>) {
    for (at, (x, y, z), look) in pending {
        push(log, at, name, look.kind(), format!("{x},{y},{z} unloaded"));
    }
}
