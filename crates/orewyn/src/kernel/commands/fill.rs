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
use crate::kernel::tick::State;

impl State {
    fn try_fill(&mut self, by: Source, i: &Invocation) -> Result<String, String> {
        let world = self.world_of_source(by);
        let from = self.block_pos(by, &world, i.arg("from"))?;
        let to = self.block_pos(by, &world, i.arg("to"))?;
        let registry = self.registry_of(&world)?;
        let mut change = Change::of(self, &registry, i)?;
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
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        let air = editor.chunks.air();
        let (mut count, mut told) = (0u64, Vec::new());
        // Vanilla's order: x first, then y, then z.
        for z in low[2]..=high[2] {
            for y in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    let pos = [x, y, z];
                    let Some(current) = editor.chunks.state(pos) else {
                        continue;
                    };
                    let kept = change.mode == Mode::Keep && current != air;
                    let filtered = filter.as_ref().is_some_and(|(f, data)| {
                        !f.holds(&registry, current)
                            || data
                                .as_ref()
                                .is_some_and(|d| !d.held_by(editor.chunks.block_entity(pos)))
                    });
                    if kept || filtered {
                        continue;
                    }
                    let (counts, tell) =
                        change.apply(&mut editor, pos, change.at(air, pos, [low, high]));
                    count += u64::from(counts);
                    if tell {
                        told.push(pos);
                    }
                }
            }
        }
        for pos in told {
            editor.notify(pos);
        }
        for pos in change.written {
            self.block_entity_written(&world, pos);
        }
        if count == 0 {
            return Err("No blocks were filled".to_owned());
        }
        Ok(format!("Successfully filled {count} block(s)"))
    }

    /// The filter of `fill`, if the command has one.
    fn filter(
        &self,
        registry: &BlockRegistry,
        i: &Invocation,
    ) -> Result<Option<(Predicate, Option<BlockData>)>, String> {
        let Some(text) = i.args.get("filter") else {
            return Ok(None);
        };
        let (predicate, data) = block_arg::predicate(registry, &self.commands.block_tags, text)?;
        Ok(Some((predicate, self.block_data(data)?)))
    }
}

pub(super) fn fill(st: &mut State, by: Source, i: &Invocation) {
    match st.try_fill(by, i) {
        Ok(said) => st.success(by, &said),
        Err(why) => st.reply(by, &why),
    }
}
