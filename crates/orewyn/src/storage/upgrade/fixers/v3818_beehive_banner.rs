//! 1.20.5: beehives and banner patterns take the names that the item components use.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{
    compound, dye_name, int_at, rename_key, str_at, text_tag,
};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::each;

pub(crate) const FIXER: Fixer = Fixer {
    block_entity: Some(block_entity),
    ..Fixer::new(3818, "beehive and banner fields")
};

/// The short code of a banner pattern and its id.
const PATTERNS: &str = "b=base bl=square_bottom_left br=square_bottom_right tl=square_top_left \
    tr=square_top_right bs=stripe_bottom ts=stripe_top ls=stripe_left rs=stripe_right \
    cs=stripe_center ms=stripe_middle drs=stripe_downright dls=stripe_downleft ss=small_stripes \
    cr=cross sc=straight_cross bt=triangle_bottom tt=triangle_top bts=triangles_bottom \
    tts=triangles_top ld=diagonal_left rd=diagonal_up_right lud=diagonal_up_left \
    rud=diagonal_right mc=circle mr=rhombus vh=half_vertical hh=half_horizontal \
    vhr=half_vertical_right hhb=half_horizontal_bottom bo=border cbo=curly_border gra=gradient \
    gru=gradient_up bri=bricks glb=globe cre=creeper sku=skull flo=flower moj=mojang pig=piglin";

fn block_entity(c: &mut NbtCompound) -> Result<(), FixError> {
    match str_at(c, "id") {
        Some("minecraft:beehive") => {
            rename_key(c, "Bees", "bees");
            each(c, "bees", |bee| {
                let data = bee.remove("EntityData").unwrap_or_else(|| compound([]));
                bee.insert("entity_data", data);
                rename_key(bee, "TicksInHive", "ticks_in_hive");
                rename_key(bee, "MinOccupationTicks", "min_ticks_in_hive");
                Ok(())
            })
        }
        Some("minecraft:banner") => {
            rename_key(c, "Patterns", "patterns");
            each(c, "patterns", layer)
        }
        _ => Ok(()),
    }
}

#[expect(clippy::unnecessary_wraps, reason = "a `Fixer` hook")]
fn layer(c: &mut NbtCompound) -> Result<(), FixError> {
    if let Some(Nbt::String(code)) = c.remove("Pattern") {
        let name = PATTERNS
            .split_whitespace()
            .filter_map(|p| p.split_once('='))
            .find(|(short, _)| *short == code)
            .map_or_else(|| code.clone(), |(_, id)| format!("minecraft:{id}"));
        c.insert("pattern", text_tag(name));
    }
    let color = dye_name(int_at(c, "Color").unwrap_or(0));
    c.remove("Color");
    c.insert("color", text_tag(color));
    Ok(())
}
