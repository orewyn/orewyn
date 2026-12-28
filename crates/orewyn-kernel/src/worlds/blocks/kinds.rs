//! What a block state's block is, beyond its name.

use crate::worlds::Worlds;

impl Worlds {
    /// The block entity type of the block of a state, empty for a block without one.
    ///
    /// # Errors
    ///
    /// When there is no registry, or no such ID.
    pub fn block_entity_of(&self, id: u32) -> Result<String, String> {
        let reg = self.registry_or_err()?;
        let block = reg
            .block_name(id)
            .ok_or_else(|| format!("no block state {id}"))?;
        Ok(reg.block_entity_of(block).unwrap_or_default().to_owned())
    }
}
