//! 5006: block states are `{id, properties}` instead of `{Name, Properties}`.

use orewyn_protocol::NbtCompound;

use crate::upgrade::fixer::{FixError, Fixer};
use crate::upgrade::nbt_values::rename_key;
use crate::upgrade::walk;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(|c| walk::block_states(c, &mut rename)),
    block_entity: Some(|e| walk::entity_block_state(e, rename)),
    ..Fixer::new(5006, "rename the fields of block states")
};

#[expect(clippy::unnecessary_wraps, reason = "a walker callback")]
fn rename(state: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(state, "Name", "id");
    rename_key(state, "Properties", "properties");
    Ok(())
}
