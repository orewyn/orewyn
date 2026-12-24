//! 1.20: signs get a front and a back text.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::text::EMPTY;
use crate::storage::upgrade::block_entities::util::{bool_tag, list, str_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(3439, "two-sided sign text")
};

fn lines(c: &mut NbtCompound, prefix: &str) -> [Option<Nbt>; 4] {
    std::array::from_fn(|i| c.remove(&format!("{prefix}{}", i + 1)))
}

fn side(messages: Vec<Nbt>, color: Nbt, glowing: Nbt) -> NbtCompound {
    NbtCompound::new()
        .with("messages", list(messages))
        .with("color", color)
        .with("has_glowing_text", glowing)
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    if !matches!(
        str_at(c, "id"),
        Some("minecraft:sign" | "minecraft:hanging_sign")
    ) {
        return Ok(());
    }
    let front: Vec<Nbt> = lines(c, "Text")
        .into_iter()
        .map(|l| l.unwrap_or_else(|| text_tag(EMPTY)))
        .collect();
    let filtered = lines(c, "FilteredText");
    let color = c.remove("Color").unwrap_or_else(|| text_tag("black"));
    let glowing = c.remove("GlowingText").unwrap_or_else(|| bool_tag(false));
    let mut front_text = side(front.clone(), color, glowing);
    if filtered.iter().any(Option::is_some) {
        let filtered = filtered.into_iter().zip(&front);
        let filtered = filtered.map(|(f, line)| f.unwrap_or_else(|| line.clone()));
        front_text.insert("filtered_messages", list(filtered.collect()));
    }
    let back = vec![text_tag(EMPTY); 4];
    let back_text = side(back, text_tag("black"), bool_tag(false));
    c.insert("front_text", Nbt::Compound(front_text));
    c.insert("back_text", Nbt::Compound(back_text));
    c.insert("is_waxed", bool_tag(false));
    c.insert("_filtered_correct", bool_tag(true));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::upgrade::block_entities::util::{compound_at, list_at};

    #[test]
    fn a_1_18_sign_gets_two_sides() {
        let mut sign = NbtCompound::new()
            .with("id", text_tag("minecraft:sign"))
            .with("Text2", text_tag("{\"text\":\"hi\"}"))
            .with("Color", text_tag("red"))
            .with("GlowingText", Nbt::Byte(1));
        block_entity(&mut sign).unwrap();
        let front = compound_at(&sign, "front_text").unwrap();
        let lines = list_at(front, "messages").unwrap();
        assert_eq!(lines[0], text_tag(EMPTY));
        assert_eq!(lines[1], text_tag("{\"text\":\"hi\"}"));
        assert_eq!(front.get("color"), Some(&text_tag("red")));
        assert_eq!(front.get("has_glowing_text"), Some(&Nbt::Byte(1)));
        assert!(sign.get("Text2").is_none() && sign.get("Color").is_none());
        assert!(compound_at(&sign, "back_text").is_some());
    }
}
