//! Where an end crystal goes: on obsidian or bedrock with air above and nothing in the way.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::TickRandom;
use orewyn_shared::world::{PlacedBody, SavedPlaced};

use super::{Planned, uuid};
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::minecart::{HEIGHT, WIDTH};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// `ponytail:` loose items and orbs do not keep it out. Upgrade path: their boxes.
    pub(super) fn plan_crystal(
        &mut self,
        player: EntityId,
        clicked: Pos,
        random: &mut TickRandom,
    ) -> Result<Option<Planned>, String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        let base = self.name_of_block(&world, clicked);
        if !matches!(base, Some("minecraft:obsidian" | "minecraft:bedrock")) {
            return Err("an end crystal stands on obsidian or bedrock".to_owned());
        }
        let [x, y, z] = clicked;
        let above = [x, y + 1, z];
        let air = ["minecraft:air", "minecraft:cave_air", "minecraft:void_air"];
        let name = self.name_of_block(&world, above);
        if !name.is_some_and(|n| air.contains(&n)) {
            return Ok(None);
        }
        let min = above.map(f64::from);
        let space = Aabb {
            min: min.into(),
            max: [min[0] + 1.0, min[1] + 2.0, min[2] + 1.0].into(),
        };
        if self.anyone_in(&world, above, &space) {
            return Ok(None);
        }
        let at = [min[0] + 0.5, min[1], min[2] + 0.5];
        let entity = SavedPlaced {
            uuid: uuid(random),
            position: at.into(),
            rotation: [0.0; 2].into(),
            body: PlacedBody::Crystal {
                show_bottom: false,
                beam: None,
            },
            nbt: Vec::new(),
            values: Vec::new(),
        };
        Ok(Some(Planned {
            entity,
            cells: vec![above],
            sound: None,
            from: at,
        }))
    }

    /// Whether a player, mob, cart or placed entity is in `space`, near the block `at`.
    fn anyone_in(&mut self, world: &str, at: Pos, space: &Aabb) -> bool {
        let inside = |body: Aabb| space.intersects(&body);
        let mut players = self.players.values();
        let player = players.any(|&p| self.player_box(world, p).is_some_and(inside));
        let near = self.entities.all.near(world, space);
        let mob = near.iter().any(|id| {
            self.entities.all.get(id).is_some_and(|e| {
                let size = mob_size(e);
                size.is_some_and(|(w, h)| inside(Aabb::of_entity(e.position.into(), w, h)))
            })
        });
        let carts = self.known_carts(world);
        let cart = carts
            .iter()
            .any(|&(_, at)| inside(Aabb::of_entity(at.into(), WIDTH, HEIGHT)));
        let placed = self.chunks.get(world).map(|c| c.placed_near(at));
        let placed = placed.unwrap_or_default().iter().any(|p| {
            let size = self.hanging_size(p);
            inside(crate::kernel::structure_blocks::placed_box(p, size))
        });
        player || mob || cart || placed
    }
}
