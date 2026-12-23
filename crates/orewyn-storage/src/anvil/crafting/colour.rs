//! Transmuting, which dyes boxes and bundles and copies maps, dyeing and shields.

use orewyn_model::item::{ItemStack, Made};
use orewyn_protocol::Nbt;

use super::stack::{components, entries, list, number, with};
use super::{Placed, Special};

const DYED_COLOR: &str = "minecraft:dyed_color";
const PATTERNS: &str = "minecraft:banner_patterns";

/// The texture tints of the dyes, in the order of vanilla's `DyeColor`.
const TINTS: [u32; 16] = [
    0xF9_FFFE, 0xF9_801D, 0xC7_4EBD, 0x3A_B3DA, 0xFE_D83D, 0x80_C71F, 0xF3_8BAA, 0x47_4F52,
    0x9D_9D97, 0x16_9C9C, 0x89_32B8, 0x3C_44AA, 0x83_5432, 0x5E_7C16, 0xB0_2E26, 0x1D_1D21,
];

pub(super) fn transmute(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Transmute {
        input,
        material,
        materials,
        result,
        count,
        add_materials,
    } = recipe
    else {
        return None;
    };
    let mut found = None;
    let mut added: u8 = 0;
    for &(_, stack) in items {
        if input.contains(&stack.kind.id) {
            if found.replace(stack).is_some() {
                return None;
            }
        } else if material.contains(&stack.kind.id) {
            added = added.saturating_add(1);
        } else {
            return None;
        }
    }
    let found = found.filter(|_| materials.contains(&added))?;
    let total = if *add_materials {
        added.saturating_add(*count)
    } else {
        *count
    };
    let kind = result.as_ref().unwrap_or(&found.kind);
    let made = with(kind, total, found.damage, &components(found))?;
    // Dyeing a red box red is no recipe.
    (total != 1 || !made.same_as(found)).then(|| made.into())
}

/// Vanilla's `DyedItemColor.applyDyes`: the average colour at the average brightness.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "Java float arithmetic on colour channels"
)]
fn mix(colors: &[u32]) -> i32 {
    let channels = |c: u32| [16, 8, 0].map(|shift| (c >> shift) & 0xFF);
    let mut total = [0_u32; 3];
    let mut intensity = 0;
    for color in colors {
        let parts = channels(*color);
        intensity += parts.into_iter().max().unwrap_or(0);
        for (sum, part) in total.iter_mut().zip(parts) {
            *sum += part;
        }
    }
    let n = u32::try_from(colors.len()).unwrap_or(1).max(1);
    let average = total.map(|c| c / n);
    let wanted = intensity as f32 / n as f32;
    let have = average.into_iter().max().unwrap_or(0) as f32;
    let [r, g, b] = average.map(|c| (c as f32 * wanted / have) as u32);
    ((r << 16) | (g << 8) | b).cast_signed()
}

pub(super) fn dye(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Dye {
        target,
        dye,
        result,
    } = recipe
    else {
        return None;
    };
    let mut found: Option<&ItemStack> = None;
    let mut colors = Vec::new();
    for &(_, stack) in items {
        if target.contains(&stack.kind.id) {
            if found.replace(stack).is_some() {
                return None;
            }
        } else {
            let tint = stack.kind.dye.filter(|_| dye.contains(&stack.kind.id))?;
            colors.push(TINTS.get(usize::from(tint)).copied()?);
        }
    }
    let found = found.filter(|_| !colors.is_empty())?;
    let mut kept = components(found);
    if let Some(old) = number(kept.get(DYED_COLOR)) {
        colors.push(old.cast_unsigned());
    }
    kept.insert(DYED_COLOR, Nbt::Int(mix(&colors)));
    with(result, 1, found.damage, &kept).map(Made::from)
}

pub(super) fn shield(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Shield {
        banner,
        target,
        result,
    } = recipe
    else {
        return None;
    };
    let &[(_, a), (_, b)] = items.as_slice() else {
        return None;
    };
    let (flag, plain) = if banner.contains(&a.kind.id) {
        (a, b)
    } else {
        (b, a)
    };
    if !banner.contains(&flag.kind.id) || !target.contains(&plain.kind.id) {
        return None;
    }
    let mut kept = components(plain);
    if !entries(&kept, PATTERNS).is_empty() {
        return None;
    }
    let color = flag.kind.name.strip_prefix("minecraft:")?;
    let color = color.strip_suffix("_banner")?;
    let patterns = entries(&components(flag), PATTERNS).to_vec();
    kept.insert(PATTERNS, list(patterns));
    kept.insert("minecraft:base_color", Nbt::String(color.to_owned()));
    with(result, 1, plain.damage, &kept).map(Made::from)
}
