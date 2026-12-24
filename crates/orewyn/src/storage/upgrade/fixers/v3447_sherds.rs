//! 1.20: pottery shards are renamed to sherds.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::rename;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(3447, "pottery sherds")
};

macro_rules! sherds {
    ($($name:literal)*) => {
        &[$((
            concat!("minecraft:", $name, "_pottery_shard"),
            concat!("minecraft:", $name, "_pottery_sherd"),
        )),*]
    };
}

const SHERDS: &[(&str, &str)] = sherds!("angler" "archer" "arms_up" "blade" "brewer" "burn"
    "danger" "explorer" "friend" "heart" "heartbreak" "howl" "miner" "mourner" "plenty" "prize"
    "sheaf" "shelter" "skull" "snort");

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::pot_sherds(c, SHERDS);
    Ok(())
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    rename::item(c, SHERDS)
}
