//! The search of `locate poi`: the point of the blocks nearest in a straight line, at most
//! [`LOCATE_REACH`] blocks away.

use orewyn_shared::world::behaviour::Pos;

use super::super::Source;
use super::Search;
use crate::kernel::chunks::LOCATE_REACH;
use crate::kernel::tick::State;
use crate::kernel::worlds::reads::poi_wanted;

impl State {
    /// A search of the blocks of the sender's world.
    pub(super) fn poi_search(&self, by: &Source, name: &str, from: Pos) -> Result<Search, String> {
        let wanted = poi_wanted(name, &self.commands.poi_tags).ok_or_else(|| {
            let (kind, id) = name
                .strip_prefix('#')
                .map_or(("element", name), |tag| ("tag", tag));
            format!("Can't find {kind} '{id}' of type 'minecraft:point_of_interest_type'")
        })?;
        let survey = self
            .chunks
            .get(&by.world)
            .and_then(|chunks| chunks.survey(from, LOCATE_REACH, wanted))
            .ok_or("This world has no blocks to search")?;
        Ok(Box::new(move || survey.nearest()))
    }
}
