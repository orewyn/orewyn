//! 3812: a wolf with the old maximum health of 20 has 40.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{ensure_namespaced, is_id, str_at};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::each;
use crate::storage::upgrade::nbt_values::double_or;

pub(crate) const FIXER: Fixer = Fixer {
    entity: Some(entity),
    ..Fixer::new(3812, "wolf health")
};

fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !is_id(c, "minecraft:wolf") {
        return Ok(());
    }
    let mut adjusted = false;
    each(c, "Attributes", |a| {
        let name = str_at(a, "Name").map(ensure_namespaced);
        #[expect(clippy::float_cmp, reason = "vanilla compares exactly")]
        if name.as_deref() == Some("minecraft:generic.max_health")
            && double_or(a, "Base", 0.0) == 20.0
        {
            a.insert("Base", Nbt::Double(40.0));
            adjusted = true;
        }
        Ok(())
    })?;
    if adjusted && let Some(Nbt::Float(health)) = c.get("Health") {
        let doubled = health * 2.0;
        c.insert("Health", Nbt::Float(doubled));
    }
    Ok(())
}
