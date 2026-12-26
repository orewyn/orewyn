//! Holding a break or a placement back, and raising its event.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::using::{IGNITE, USE_BUCKET};
use super::{Asked, BREAK_BLOCK, Intent, Mined, PLACE_BLOCK, Placing, Waiting};
use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::{Body, BuildAct, BuildCall};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// Where the other half of a door, a tall plant or a bed is, by the properties of one half.
fn other_half([x, y, z]: Pos, properties: &[(&str, &str)]) -> Option<Pos> {
    let get = |name| properties.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
    match (get("half"), get("part"), get("facing")) {
        // Stairs and trapdoors say `top` and `bottom`.
        (Some("upper"), ..) => Some([x, y - 1, z]),
        (Some("lower"), ..) => Some([x, y + 1, z]),
        (_, Some(part @ ("head" | "foot")), Some(facing)) => {
            // The head lies where the bed faces.
            let step = if part == "foot" { 1 } else { -1 };
            Some(match facing {
                "north" => [x, y, z - step],
                "south" => [x, y, z + step],
                "west" => [x - step, y, z],
                _ => [x + step, y, z],
            })
        }
        _ => None,
    }
}

impl State {
    /// The blocks that break with the one at `pos`, that one first, and what each leaves.
    fn breaking(&mut self, player: EntityId, pos: Pos) -> Option<Vec<(Pos, u32, u32)>> {
        let world = self.members.get(&player)?;
        let chunks = self.chunks.get_mut(world)?;
        let registry = chunks.registry()?;
        let state = chunks.state(pos)?;
        let properties: Vec<(&str, &str)> = registry
            .state(state)?
            .properties
            .iter()
            .map(|(k, v)| (&**k, &**v))
            .collect();
        let other = other_half(pos, &properties).and_then(|at| {
            let other = chunks.state(at)?;
            (registry.block_name(other) == registry.block_name(state)).then_some((at, other))
        });
        let mut changed = Changed::default();
        let editor = Editor::new(chunks, &mut changed);
        let air = editor.chunks.air();
        let blocks = [Some((pos, state)), other].into_iter().flatten();
        Some(
            blocks
                .map(|(at, was)| (at, was, editor.left_behind(was, air)))
                .collect(),
        )
    }

    pub(in crate::kernel::blocks) fn hold_break(
        &mut self,
        player: EntityId,
        pos: Pos,
        mined: Option<Mined>,
    ) -> Result<(), String> {
        self.may_use_game_master(player, &[], Some(pos))?;
        let updates = self
            .breaking(player, pos)
            .ok_or("the chunk is not loaded")?;
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        let mut loot = Vec::new();
        if mined.is_some_and(|m| m.harvests) {
            for &(at, was, _) in &updates {
                loot.extend(self.block_loot(&world, at, was, Some(player), None));
            }
        }
        let drops = tally(&loot);
        let gives = mined.filter(|m| m.harvests);
        let gives = gives.and_then(|_| self.experience_at(player, pos));
        let experience = gives.map_or(0, |(_, points)| points);
        let inventory = self.inventory(player);
        let (slot, tool) = (inventory.selected, inventory.held().cloned());
        let act = BuildAct::Break {
            block: pos,
            tool: tool.as_ref().map(|t| t.kind.name.clone()),
            drops,
            experience,
        };
        let intent = Intent::Break {
            pos,
            mined,
            slot,
            tool,
            loot,
            experience,
        };
        self.hold_build(player, updates, act, intent)
    }

    pub(in crate::kernel::blocks) fn hold_place(
        &mut self,
        player: EntityId,
        against: Pos,
        placing: Placing,
    ) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self.chunks.get(world).ok_or("this world has no blocks")?;
        let updates = placing
            .states
            .iter()
            .filter_map(|&(at, to)| Some((at, chunks.state(at)?, to)))
            .collect();
        let item = placing.held.kind.name.clone();
        let act = if item == "minecraft:powder_snow_bucket" {
            BuildAct::Bucket { item }
        } else {
            BuildAct::Place { against, item }
        };
        self.hold_build(player, updates, act, Intent::Place(placing))
    }

    pub(super) fn hold_build(
        &mut self,
        player: EntityId,
        updates: Vec<(Pos, u32, u32)>,
        act: BuildAct,
        intent: Intent,
    ) -> Result<(), String> {
        let world = self.members.get(&player);
        let same = |other| self.members.get(&other) == world;
        if self.blocks.asked.covers(same, &updates) {
            return Err("the block waits for a plugin already".to_owned());
        }
        // The dig or the use was noted for acknowledgement before it came here.
        let sequence = self.blocks.acks.get(&player).copied().unwrap_or_default();
        let asked: &mut Asked = &mut self.blocks.asked;
        asked.next += 1;
        asked.new.push(asked.next);
        let waiting = Waiting {
            player,
            sequence,
            updates,
            act,
            intent,
        };
        asked.held.insert(asked.next, waiting);
        Ok(())
    }

    /// The events of what was held back since the last raise, in that order.
    pub(crate) fn build_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.blocks.asked.new)
            .into_iter()
            .filter_map(|ticket| {
                let waiting = self.blocks.asked.held.get(&ticket)?;
                // Who left since gets no event, and no handle again.
                if !self.members.contains_key(&waiting.player) {
                    self.blocks.asked.held.remove(&ticket);
                    return None;
                }
                let (player, updates, act) =
                    (waiting.player, waiting.updates.clone(), waiting.act.clone());
                let event = match act {
                    BuildAct::Break { .. } => BREAK_BLOCK,
                    BuildAct::Place { .. } => PLACE_BLOCK,
                    BuildAct::Bucket { .. } => USE_BUCKET,
                    BuildAct::Ignite { .. } => IGNITE,
                };
                Some(New {
                    event: event.to_owned(),
                    world: self.members.get(&player).cloned().unwrap_or_default(),
                    region: self.parts.region_of(player).map(|(_, k)| *k),
                    body: Body::Build(BuildCall {
                        player: self.handles.ensure(player),
                        updates,
                        act,
                        ticket,
                    }),
                    reply: None,
                })
            })
            .collect()
    }
}

/// Each kind of item among the stacks and how many of it.
pub(crate) fn tally(loot: &[ItemStack]) -> Vec<(String, u32)> {
    let mut drops: Vec<(String, u32)> = Vec::new();
    for stack in loot {
        let count = u32::from(stack.count);
        match drops.iter_mut().find(|(item, _)| *item == stack.kind.name) {
            Some((_, total)) => *total += count,
            None => drops.push((stack.kind.name.clone(), count)),
        }
    }
    drops
}
