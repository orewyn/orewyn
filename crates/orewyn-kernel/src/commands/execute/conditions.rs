//! The conditions of `execute if` and `execute unless`, and `in`.

use crate::model::command::{ArgKind, Op, Step};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::super::Source;
use super::super::block_arg::{self, full_id};
use crate::kernel::tick::State;

/// The most blocks that `if blocks` compares, vanilla's `max_block_modifications`.
const MAX_BLOCKS: i64 = 32_768;

/// The blocks between two corners.
fn corners(a: Pos, b: Pos) -> (Pos, Pos) {
    (
        [0, 1, 2].map(|i| a[i].min(b[i])),
        [0, 1, 2].map(|i| a[i].max(b[i])),
    )
}

/// How far the nether's coordinates are from the overworld's.
fn scale(dimension: &str) -> f64 {
    if dimension == "minecraft:the_nether" {
        8.0
    } else {
        1.0
    }
}

impl State {
    fn dimension_of(&self, world: &str) -> Option<&str> {
        self.chunks.get(world).map(BlockView::dimension_type)
    }

    /// The source in another dimension: the world of it that belongs to the source's, or
    /// else the first that there is, with `x` and `z` at its scale.
    pub(super) fn enter(&self, by: &Source, dimension: &str) -> Result<Source, String> {
        let wanted = full_id(dimension);
        let is = |world: &str| self.dimension_of(world) == Some(wanted.as_str());
        let linked = self.chunks.get(&by.world).map(|c| c.links().worlds());
        let world = std::iter::once(by.world.as_str())
            .chain(linked.into_iter().flatten())
            .chain(self.chunks.keys().map(String::as_str))
            .find(|w| is(w))
            .ok_or_else(|| format!("Unknown dimension '{wanted}'"))?
            .to_owned();
        let from = self.dimension_of(&by.world).map_or(1.0, scale);
        let factor = from / scale(&wanted);
        let mut next = by.clone();
        let [x, y, z] = by.position;
        next.position = [x * factor, y, z * factor];
        next.world = world;
        Ok(next)
    }

    /// Whether the two boxes of `if blocks` are alike, and how many blocks were compared.
    fn same_blocks(&self, by: &Source, step: &Step) -> Result<Option<i64>, String> {
        let pos = |name| self.block_pos(by, &by.world, step.arg(name));
        let (low, high) = corners(pos("start")?, pos("end")?);
        let to = pos("destination")?;
        let volume: i64 = (0..3).map(|i| i64::from(high[i] - low[i]) + 1).product();
        if volume > MAX_BLOCKS {
            return Err(format!(
                "Too many blocks in the specified area (maximum {MAX_BLOCKS}, specified {volume})"
            ));
        }
        let chunks = self
            .chunks
            .get(&by.world)
            .ok_or("That position is not loaded")?;
        let air = chunks.air();
        let masked = step.arg("mode") == "masked";
        let mut compared = 0;
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    let here = [x, y, z];
                    let there = [0, 1, 2].map(|i| to[i] + here[i] - low[i]);
                    let source = chunks.state(here).ok_or("That position is not loaded")?;
                    if masked && source == air {
                        continue;
                    }
                    // `ponytail:` the data of block entities is not compared. Upgrade path:
                    // compare their tags as vanilla does.
                    if chunks.state(there) != Some(source) {
                        return Ok(None);
                    }
                    compared += 1;
                }
            }
        }
        Ok(Some(compared))
    }

    /// Whether what a condition names is so, `unless` not yet applied, and how many the
    /// answer counts.
    fn holds(&self, by: &Source, step: &Step) -> Result<(bool, Option<i64>), String> {
        let plain = |yes| Ok((yes, None));
        match step.op {
            Op::Entity => {
                let found = self.find(by, &ArgKind::Entities, step.arg("targets"))?;
                let count = i64::try_from(found.len()).unwrap_or(i64::MAX);
                Ok((count > 0, Some(count)))
            }
            Op::Blocks => {
                let same = self.same_blocks(by, step)?;
                Ok((same.is_some(), same))
            }
            Op::Block => {
                let pos = self.block_pos(by, &by.world, step.arg("pos"))?;
                let registry = self.registry_of(&by.world)?;
                // `ponytail:` data in braces is not compared, as above.
                let tags = &self.commands.block_tags;
                let (wanted, _) = block_arg::predicate(&registry, tags, step.arg("block"))?;
                let state = self.chunks.get(&by.world).and_then(|c| c.state(pos));
                plain(state.is_some_and(|s| wanted.holds(&registry, s)))
            }
            Op::Dimension => {
                let wanted = full_id(step.arg("dimension"));
                plain(self.dimension_of(&by.world) == Some(wanted.as_str()))
            }
            Op::Loaded => {
                let at = self
                    .vec3(by, step.arg("pos"), false)
                    .ok_or("Expected a block position")?;
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "a cast of floats saturates"
                )]
                let [x, _, z] = at.map(|v| v.floor() as i32);
                let chunks = self.chunks.get(&by.world);
                plain(chunks.is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some()))
            }
            Op::Biome => {
                let pos = self.block_pos(by, &by.world, step.arg("pos"))?;
                plain(self.is_biome(by, pos, step.arg("biome"))?)
            }
            _ => Err("Not a condition".to_owned()),
        }
    }

    fn is_biome(&self, by: &Source, pos: Pos, wanted: &str) -> Result<bool, String> {
        let wanted = full_id(wanted);
        let id = self.chunks.get(&by.world).and_then(|c| c.biome(pos));
        let here = id.and_then(|id| self.commands.biomes.get(id as usize));
        if let Some(tag) = wanted.strip_prefix('#') {
            let tagged = self.commands.biome_tags.get(tag);
            let tagged = tagged.ok_or_else(|| format!("Unknown biome tag '{tag}'"))?;
            return Ok(here.is_some_and(|b| tagged.contains(b)));
        }
        if !self.commands.biomes.contains(&wanted) {
            return Err(format!(
                "Can't find element '{wanted}' of type 'minecraft:worldgen/biome'"
            ));
        }
        Ok(here == Some(&wanted))
    }

    /// Whether a source goes on past a condition. One that cannot be asked stops it.
    pub(super) fn passes_condition(&mut self, by: &Source, step: &Step) -> bool {
        if step.op == Op::Function {
            return self.function_passes(by, step.arg("name")) != step.not;
        }
        match self.holds(by, step) {
            Ok((yes, _)) => yes != step.not,
            Err(why) => {
                self.reply(by, &why);
                false
            }
        }
    }

    /// Answers a chain that ends in a condition, in vanilla's words.
    pub(super) fn answer_condition(&mut self, by: &Source, step: &Step) {
        match self.holds(by, step) {
            Ok((yes, count)) => {
                let passed = yes != step.not;
                let word = if passed { "passed" } else { "failed" };
                // `unless` that fails counts what it found, `if` that passes what matched.
                let counted = count.filter(|_| yes);
                let said = counted.map_or_else(
                    || format!("Test {word}"),
                    |n| format!("Test {word}. Count: {n}"),
                );
                // `return run` answers what matched, or whether it held.
                let counted = counted.filter(|_| passed);
                self.result(counted.unwrap_or_else(|| i64::from(passed)));
                if passed {
                    self.answer(by, &said);
                } else {
                    self.reply(by, &said);
                }
            }
            Err(why) => self.reply(by, &why),
        }
    }
}
