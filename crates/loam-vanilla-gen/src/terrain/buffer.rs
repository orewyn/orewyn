//! The blocks a chunk is filled into.

use super::Block;

/// A chunk's blocks between two heights, and the positions that need a fluid update.
pub struct ChunkBuffer {
    min_y: i32,
    height: usize,
    blocks: Vec<Block>,
    /// Block positions marked for post processing (`markPosForPostProcessing`).
    pub post_process: Vec<[i32; 3]>,
}

impl ChunkBuffer {
    /// An all-air chunk of `height` blocks from `min_y`.
    #[must_use]
    pub fn new(min_y: i32, height: usize) -> Self {
        Self {
            min_y,
            height,
            blocks: vec![Block::air(); height * 256],
            post_process: Vec::new(),
        }
    }

    /// The lowest block Y.
    #[must_use]
    pub fn min_y(&self) -> i32 {
        self.min_y
    }

    /// The highest block Y.
    #[must_use]
    pub fn max_y(&self) -> i32 {
        self.min_y + self.height as i32 - 1
    }

    fn index(&self, x: i32, y: i32, z: i32) -> usize {
        ((y - self.min_y) as usize * 16 + (z & 15) as usize) * 16 + (x & 15) as usize
    }

    /// The block at a position; air outside the heights. Only X and Z modulo 16 count.
    #[must_use]
    pub fn get(&self, x: i32, y: i32, z: i32) -> Block {
        if y < self.min_y || y > self.max_y() {
            return Block::air();
        }
        self.blocks[self.index(x, y, z)].clone()
    }

    /// Sets a block; ignored outside the heights.
    pub fn set(&mut self, x: i32, y: i32, z: i32, block: Block) {
        if y >= self.min_y && y <= self.max_y() {
            let i = self.index(x, y, z);
            self.blocks[i] = block;
        }
    }

    /// `markPosForPostProcessing`.
    pub fn mark(&mut self, x: i32, y: i32, z: i32) {
        self.post_process.push([x, y, z]);
    }
}
