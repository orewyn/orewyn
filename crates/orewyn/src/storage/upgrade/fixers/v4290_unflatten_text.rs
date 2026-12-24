//! 1.21.5: text components are NBT, not JSON strings.

use crate::protocol::NbtCompound;

use crate::storage::upgrade::block_entities::text;
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    item: Some(item),
    ..Fixer::new(4290, "text components as NBT")
};

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    text::block_entity(c, &mut text::unflatten)
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    text::item(c, &mut text::unflatten)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
pub(crate) fn entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(name) = c.get_mut("CustomName") {
        text::unflatten(name);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::protocol::Nbt;

    use super::*;
    use crate::storage::upgrade::block_entities::util::{compound, text_tag};

    #[test]
    fn json_text_becomes_nbt() {
        let mut chest = NbtCompound::new().with(
            "CustomName",
            text_tag("{\"text\":\"Loot\",\"bold\":true,\"extra\":[\"!\",{\"text\":\"?\"}]}"),
        );
        block_entity(&mut chest).unwrap();
        let extra = crate::storage::upgrade::block_entities::util::list(vec![
            compound([("", text_tag("!"))]),
            compound([("text", text_tag("?"))]),
        ]);
        let want = compound([
            ("bold", Nbt::Byte(1)),
            ("extra", extra),
            ("text", text_tag("Loot")),
        ]);
        assert_eq!(chest.get("CustomName"), Some(&want));
    }

    #[test]
    fn text_that_is_not_json_stays() {
        let mut tag = text_tag("plain words");
        text::unflatten(&mut tag);
        assert_eq!(tag, text_tag("plain words"));
    }
}
