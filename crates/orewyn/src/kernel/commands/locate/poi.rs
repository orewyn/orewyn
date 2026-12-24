//! The search of `locate poi` (vanilla's `findClosestWithType`): the point of the blocks
//! nearest in a straight line, at most [`REACH`] blocks away.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::poi::{Point, poi_types};
use orewyn_shared::world::provider::Found;

use super::super::Source;
use super::Search;
use crate::kernel::tick::State;

/// How far `locate poi` looks, in blocks.
const REACH: i32 = 256;

impl State {
    /// A search of the blocks of the sender's world.
    pub(super) fn poi_search(&self, by: Source, name: &str, from: Pos) -> Result<Search, String> {
        let wanted = poi_types(name).ok_or_else(|| {
            let (kind, id) = name
                .strip_prefix('#')
                .map_or(("element", name), |tag| ("tag", tag));
            format!("Can't find {kind} '{id}' of type 'minecraft:point_of_interest_type'")
        })?;
        let survey = self
            .chunks
            .get(&self.world_of_source(by))
            .and_then(|chunks| chunks.survey(from, REACH, wanted))
            .ok_or("This world has no blocks to search")?;
        Ok(Box::new(move || Ok(nearest(&survey.finish()?, from))))
    }
}

/// The nearest of the points that are within [`REACH`].
fn nearest(points: &[Point], from: Pos) -> Option<Found> {
    let distance = |p: &Point| -> i64 {
        let gaps = p.pos.iter().zip(from);
        gaps.map(|(a, b)| i64::from(a.abs_diff(b)).pow(2)).sum()
    };
    let near = points
        .iter()
        .filter(|p| distance(p) <= i64::from(REACH).pow(2));
    near.min_by_key(|p| distance(p)).map(|p| Found {
        id: p.kind.id.to_owned(),
        at: p.pos,
    })
}
