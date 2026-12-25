//! `fill`, with vanilla's messages and limit
//! ([commands guide](../../../../docs/guides/commands.md)).

use crate::model::command::Invocation;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::MAX_BLOCK_MODIFICATIONS;

use super::Source;
use super::block_arg::{self, Predicate};
use super::block_data::{BlockData, MAX_FILL_DATA};
use super::blocks::{Change, Mode};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;

/// What `fill ... replace <filter>` matches: the block, and data that it must hold.
type Filter = (Predicate, Option<BlockData>);

/// The positions of the box, in vanilla's order: x first, then y, then z.
fn positions([low, high]: [Pos; 2]) -> impl Iterator<Item = Pos> {
    (low[2]..=high[2]).flat_map(move |z| {
        (low[1]..=high[1]).flat_map(move |y| (low[0]..=high[0]).map(move |x| [x, y, z]))
    })
}

/// Whether the filter lets the block at `pos` be changed.
fn passes(
    chunks: &WorldChunks,
    registry: &BlockRegistry,
    filter: Option<&Filter>,
    pos: Pos,
) -> bool {
    filter.is_none_or(|(block, data)| {
        chunks.state(pos).is_some_and(|s| block.holds(registry, s))
            && data
                .as_ref()
                .is_none_or(|d| d.held_by(chunks.block_entity(pos)))
    })
}

impl State {
    fn try_fill(&mut self, by: &Source, i: &Invocation) -> Result<String, String> {
        let world = by.world.clone();
        let from = self.block_pos(by, &world, i.arg("from"))?;
        let to = self.block_pos(by, &world, i.arg("to"))?;
        let registry = self.registry_of(&world)?;
        let mut change = Change::of(self, &registry, i)?;
        let keep = change.mode == Mode::Keep;
        let filter = self.filter(&registry, i)?;
        let low: Pos = std::array::from_fn(|a| from[a].min(to[a]));
        let high: Pos = std::array::from_fn(|a| from[a].max(to[a]));
        let area = (0..3)
            .map(|a| u64::from(high[a].abs_diff(low[a])) + 1)
            .fold(1u64, u64::saturating_mul);
        let limit = self.rules_of(&world).int(MAX_BLOCK_MODIFICATIONS);
        let limit = u64::from(limit.unsigned_abs());
        if area > limit {
            return Err(format!(
                "Too many blocks in the specified area (maximum {limit}, but specified \
                 {area})"
            ));
        }
        let each = change.entity.as_ref().map_or(0, Vec::len);
        let data = area.saturating_mul(u64::try_from(each).unwrap_or(u64::MAX));
        if data > MAX_FILL_DATA {
            return Err(format!(
                "Too much block data in the specified area (maximum {MAX_FILL_DATA} bytes, \
                 but specified {data})"
            ));
        }
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("That position is not loaded")?;
        // Vanilla loads the chunks between the corners; the kernel refuses instead.
        for x in (low[0] >> 4)..=(high[0] >> 4) {
            for z in (low[2] >> 4)..=(high[2] >> 4) {
                if chunks.state([x * 16, low[1], z * 16]).is_none() {
                    return Err("That position is not loaded".to_owned());
                }
            }
        }
        // Chosen before anything changes: spilling unpacks loot, which a filter could see.
        let air = chunks.air();
        let chosen: Vec<Pos> = positions([low, high])
            .filter(|&pos| {
                chunks.state(pos).is_some_and(|current| {
                    !(keep && current != air) && passes(chunks, &registry, filter.as_ref(), pos)
                })
            })
            .collect();
        if change.mode == Mode::Destroy {
            for &pos in &chosen {
                self.empty_container(&world, pos, false);
            }
        }
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("That position is not loaded")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        let (mut count, mut told) = (0u64, Vec::new());
        for pos in chosen {
            let (counts, tell) = change.apply(&mut editor, pos, change.at(air, pos, [low, high]));
            count += u64::from(counts);
            if tell {
                told.push(pos);
            }
        }
        for pos in told {
            editor.notify(pos);
        }
        for pos in change.written {
            self.command_filled(&world, pos);
            self.block_entity_written(&world, pos);
        }
        if count == 0 {
            return Err("No blocks were filled".to_owned());
        }
        Ok(format!("Successfully filled {count} block(s)"))
    }

    /// The filter of `fill`, if the command has one.
    fn filter(&self, registry: &BlockRegistry, i: &Invocation) -> Result<Option<Filter>, String> {
        let Some(text) = i.args.get("filter") else {
            return Ok(None);
        };
        let (predicate, data) = block_arg::predicate(registry, &self.commands.block_tags, text)?;
        Ok(Some((predicate, self.block_data(data)?)))
    }
}

pub(super) fn fill(st: &mut State, by: &Source, i: &Invocation) {
    match st.try_fill(by, i) {
        Ok(said) => st.success(by, &said),
        Err(why) => st.reply(by, &why),
    }
}
