use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

use super::ChunkQueue;

pub(crate) fn chunk(x: i32) -> Arc<Chunk> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let pos = ChunkPos { x, z: 0 };
    Arc::new(Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0))
}

fn order(queue: &mut ChunkQueue) -> Vec<i32> {
    std::iter::from_fn(|| queue.pop())
        .map(|c| c.pos.x)
        .collect()
}

#[test]
fn a_chunk_that_is_queued_again_goes_last_and_once() {
    let mut queue = ChunkQueue::default();
    for x in [1, 2, 3, 1] {
        queue.push(chunk(x));
    }
    assert_eq!(queue.len(), 3);
    assert_eq!(order(&mut queue), [2, 3, 1]);
    assert!(queue.is_empty());
}

#[test]
fn a_chunk_is_found_by_position_replaced_in_place_and_removed() {
    let mut queue = ChunkQueue::default();
    for x in [1, 2, 3] {
        queue.push(chunk(x));
    }
    let new = chunk(1);
    if let Some(queued) = queue.get_mut(new.pos) {
        *queued = Arc::clone(&new);
    }
    queue.remove(ChunkPos { x: 2, z: 0 });
    assert!(!queue.contains(ChunkPos { x: 2, z: 0 }));
    let first = queue.pop();
    assert!(first.is_some_and(|c| Arc::ptr_eq(&c, &new)));
    assert!(!queue.contains(new.pos));
    assert_eq!(order(&mut queue), [3]);

    queue.push(chunk(4));
    queue.clear();
    assert!(queue.is_empty() && !queue.contains(ChunkPos { x: 4, z: 0 }));
}
