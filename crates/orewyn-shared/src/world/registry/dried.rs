//! A state without its water.

use alloc::vec::Vec;

use super::BlockRegistry;

impl BlockRegistry {
    /// `state` with `waterlogged` false; a state that holds no water is unchanged.
    #[must_use]
    pub fn dried(&self, state: u32) -> u32 {
        let (Some(name), Some(info)) = (self.block_name(state), self.state(state)) else {
            return state;
        };
        let mut properties: Vec<(&str, &str)> = info.pairs().collect();
        let Some(water) = properties
            .iter_mut()
            .find(|p| *p == &("waterlogged", "true"))
        else {
            return state;
        };
        water.1 = "false";
        self.state_id(name, &properties).unwrap_or(state)
    }
}
