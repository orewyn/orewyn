//! What an enderman carries, as vanilla 26.4.1 saves it in `carriedBlockState`.

use orewyn_shared::world::BlockRegistry;

use crate::convert::{block_palette, block_state};
use crate::wire::NbtCompound;

const CARRIED: &str = "carriedBlockState";

pub(super) fn carried(blocks: &BlockRegistry, c: &NbtCompound) -> Option<u32> {
    let state = block_state(blocks, c.get(CARRIED)?, "an enderman").ok()?;
    (!blocks.is_air(state)).then_some(state)
}

pub(super) fn carry(blocks: &BlockRegistry, mut c: NbtCompound, state: u32) -> NbtCompound {
    if blocks.is_air(state) {
        c.remove(CARRIED);
    } else if let Some(entry) = block_palette(blocks, &[state])
        .ok()
        .and_then(|mut p| p.pop())
    {
        c.insert(CARRIED, entry);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::Nbt;

    const REPORT: &str = r#"{
      "minecraft:air": {"states": [{"id": 0, "default": true}]},
      "minecraft:oak_log": {"properties": {"axis": ["y","z"]}, "states": [
        {"id": 1, "default": true, "properties": {"axis": "y"}},
        {"id": 2, "properties": {"axis": "z"}}]}
    }"#;

    #[test]
    fn a_carried_block_is_saved_by_its_name_and_air_is_not_saved() {
        let blocks = BlockRegistry::from_report(REPORT).unwrap();
        let log = carry(&blocks, NbtCompound::new(), 2);
        assert_eq!(carried(&blocks, &log), Some(2));
        assert!(matches!(log.get(CARRIED), Some(Nbt::Compound(_))));
        assert_eq!(carry(&blocks, log.clone(), 0), NbtCompound::new());
        // A state that the registry lacks leaves what was saved.
        assert_eq!(carry(&blocks, log.clone(), 9), log);
    }
}
