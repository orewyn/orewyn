//! The creative client that does the steps of a case.

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::UseItemOn;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, BlockHit, DataComponent, InteractionHand, PlayerActionKind, PotionContents,
};
use orewyn::tools::testclient::protocol::{Position, PrefixedVec, VarInt};
use orewyn::tools::testclient::{Fought, Seen as Heard, TestClient};
use orewyn_shared::world::behaviour::BlockView;

use super::case::{Pos, Use};
use super::setup::{ORIGIN, world_pos};
use crate::common::building::{HOTBAR, dig, item, registry_id};
use crate::common::scene;
use crate::common::setups::told;

/// The hotbar slot that stays empty.
const EMPTY_HAND: i16 = 8;
/// Far longer than any answer takes.
const PATIENCE: Duration = Duration::from_secs(60);
/// How long one look at what arrived lasts.
const POLL: Duration = Duration::from_millis(50);
/// Where the lava that sets the player alight is, far from every case.
const LAVA: Pos = [20, 1, 0];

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
        let deadline = clock::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(clock::now());
            match self.client.next_seen(left).await.unwrap() {
                Some(Heard::BlockAck(n)) if n >= self.sequence => return,
                Some(_) => {}
                None => panic!("no acknowledgement of {}", self.sequence),
            }
        }
    }

    /// Holds `name`, or nothing, looks along `look` and takes the stance.
    async fn ready(&mut self, name: Option<&str>, (yaw, pitch): (f32, f32), sneak: bool) {
        let slot = match name {
            Some(name) => {
                let name = name.trim_start_matches("minecraft:");
                // A potion of a case is a bottle of water, as in the recorder.
                let components = if name == "potion" {
                    vec![water()]
                } else {
                    Vec::new()
                };
                self.client
                    .set_creative_stack(HOTBAR, item(name), 1, components)
                    .await
                    .unwrap();
                0
            }
            None => EMPTY_HAND,
        };
        self.client.select_slot(slot).await.unwrap();
        self.client.sneak(sneak).await.unwrap();
        self.client.look(yaw, pitch).await.unwrap();
        // The look and the stance apply in a tick before the click.
        self.barrier().await;
    }

    pub async fn use_air(&mut self, name: &str, look: (f32, f32)) {
        self.ready(Some(name), look, false).await;
        self.sequence += 1;
        let hand = InteractionHand::MainHand;
        self.client
            .use_item(hand, look, self.sequence)
            .await
            .unwrap();
    }

    pub async fn use_on(&mut self, u: &Use) {
        self.ready(u.item.as_deref(), (u.yaw, u.pitch), u.sneak)
            .await;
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

    /// Catches fire in lava outside the case, in survival, and goes into the block at `at`.
    /// Returns once the client sees that block change, or after its patience.
    pub async fn burn(&mut self, instance: &Instance, at: Pos) {
        scene::block(instance, world_pos(LAVA), "lava");
        scene::gamemode(instance, "Ann", "survival");
        scene::teleport(instance, "Ann", stand_in(LAVA));
        let deadline = clock::now() + PATIENCE;
        let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
        while !self.client.fought_in(POLL).await.unwrap().iter().any(hurt) {
            assert!(clock::now() < deadline, "the lava did not burn");
        }
        let before = self.sees(at);
        scene::teleport(instance, "Ann", stand_in(at));
        while self.sees(at) == before && clock::now() < deadline {
            self.client.fought_in(POLL).await.unwrap();
        }
        scene::gamemode(instance, "Ann", "creative");
        // The next step needs the mode, which a scene sets after its tick.
        told(&mut self.client, |s| *s == Heard::GameMode(1)).await;
    }

    pub fn sees(&self, at: Pos) -> Option<u32> {
        let [x, y, z] = world_pos(at);
        self.client.block_at(x, y, z)
    }
}

/// The middle of the floor of the block at a position of a case.
fn stand_in(at: Pos) -> [f64; 3] {
    let [x, y, z] = world_pos(at).map(f64::from);
    [x + 0.5, y, z + 0.5]
}

/// The component of a bottle of water.
fn water() -> DataComponent {
    DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", "water"))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    }
}

/// The client's blocks, at the positions of the case, at a time of day.
pub struct Seeing<'a> {
    pub player: &'a Player,
    pub day_time: u64,
}

impl BlockView for Seeing<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.player.sees(pos)
    }

    fn eyeblossom_open(&self) -> Option<bool> {
        Some((12_600..23_401).contains(&self.day_time))
    }
}
