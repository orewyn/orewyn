use super::*;
use crate::model::world_upgrade::{UPGRADE_CHUNK, UPGRADE_OLDEST};
use orewyn_storage::upgrade::VanillaUpgrade;

/// A stored chunk has the budget of stored NBT, not the 2 MiB of the network.
#[test]
fn a_chunk_over_the_network_budget_is_upgraded() {
    let data = NbtCompound::new()
        .with("DataVersion", Nbt::Int(UPGRADE_OLDEST))
        .with("mod:big", Nbt::LongArray(vec![0; 300_000]));
    let upgrade = Upgrade::new(Arc::new(VanillaUpgrade::new(5000)), false);
    let out = upgrade.apply("a chunk", UPGRADE_CHUNK, UPGRADE_OLDEST, &data);
    let out = out.unwrap();
    assert_eq!(out.get("mod:big"), data.get("mod:big"));
}
