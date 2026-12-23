//! The creative client that does the steps of a case.

use std::time::{Duration, Instant};

use orewyn_testclient::protocol::generated::play::serverbound::UseItemOn;
use orewyn_testclient::protocol::generated::types::{
    BlockFace, BlockHit, InteractionHand, PlayerActionKind,
};
use orewyn_testclient::protocol::{Position, VarInt};
use orewyn_testclient::{Seen as Heard, TestClient};
use orewyn_world::behaviour::BlockView;

use super::case::{Pos, Use};
use super::setup::{ORIGIN, world_pos};
use crate::common::building::{HOTBAR, dig, item};

/// The hotbar slot that stays empty.
const EMPTY_HAND: i16 = 8;
/// Far longer than any answer takes.
const PATIENCE: Duration = Duration::from_secs(60);

pub struct Player {
    pub client: TestClient,
    pub sequence: i32,
}

impl Player {
    /// Returns once the instance has done everything sent before, and its changes are here.
    pub async fn barrier(&mut self) {
        self.sequence += 1;
        let abort = PlayerActionKind::AbortDestroyBlock;
        dig(&mut self.client, abort, ORIGIN, self.sequence).await;
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.client.next_seen(left).await.unwrap() {
                Some(Heard::BlockAck(n)) if n >= self.sequence => return,
                Some(_) => {}
                None => panic!("no acknowledgement of {}", self.sequence),
            }
        }
    }

    pub async fn use_on(&mut self, u: &Use) {
        let slot = match &u.item {
            Some(name) => {
                let name = name.trim_start_matches("minecraft:");
                self.client
                    .set_creative_slot(HOTBAR, item(name))
                    .await
                    .unwrap();
                0
            }
            None => EMPTY_HAND,
        };
        self.client.select_slot(slot).await.unwrap();
        self.client.sneak(u.sneak).await.unwrap();
        self.client.look(u.yaw, u.pitch).await.unwrap();
        // The look and the stance apply in a tick before the click.
        self.barrier().await;
        let face = match u.face.as_str() {
            "down" => BlockFace::Down,
            "up" => BlockFace::Up,
            "north" => BlockFace::North,
            "south" => BlockFace::South,
            "west" => BlockFace::West,
            "east" => BlockFace::East,
            other => panic!("no face {other}"),
        };
        let [x, y, z] = world_pos(u.against);
        let [cursor_x, cursor_y, cursor_z] = u.cursor;
        let hit = BlockHit {
            pos: Position::new(x, y, z).unwrap(),
            face,
            cursor_x,
            cursor_y,
            cursor_z,
            inside: false,
            world_border: false,
        };
        self.sequence += 1;
        self.client
            .send_packet(&UseItemOn {
                hand: InteractionHand::MainHand,
                hit,
                sequence: VarInt(self.sequence),
            })
            .await
            .unwrap();
    }

    pub fn sees(&self, at: Pos) -> Option<u32> {
        let [x, y, z] = world_pos(at);
        self.client.block_at(x, y, z)
    }
}

/// The client's blocks, at the positions of the case.
pub struct Seeing<'a>(pub &'a Player);

impl BlockView for Seeing<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.0.sees(pos)
    }
}
