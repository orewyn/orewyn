//! Firework stars, their fading colours and rockets.

use orewyn_model::item::{ItemStack, Made};
use orewyn_protocol::{Nbt, NbtCompound};

use super::stack::{components, list, with};
use super::{Placed, Special};

const EXPLOSION: &str = "minecraft:firework_explosion";

/// The firework colours of the dyes, in the order of vanilla's `DyeColor`.
const COLORS: [i32; 16] = [
    0xF0_F0F0, 0xEB_8844, 0xC3_54CD, 0x66_89D3, 0xDE_CF2A, 0x41_CD34, 0xD8_8198, 0x43_4343,
    0xAB_ABAB, 0x28_7697, 0x7B_2FBE, 0x25_3192, 0x51_301A, 0x3B_511A, 0xB3_312C, 0x1E_1B1B,
];

fn color(stack: &ItemStack) -> Option<Nbt> {
    let color = COLORS.get(usize::from(stack.kind.dye?))?;
    Some(Nbt::Int(*color))
}

pub(super) fn rocket(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Rocket {
        shell,
        fuel,
        star,
        result,
        count,
    } = recipe
    else {
        return None;
    };
    let (mut shells, mut powder) = (0, 0_i8);
    let mut explosions = Vec::new();
    for &(_, stack) in items {
        if shell.contains(&stack.kind.id) {
            shells += 1;
        } else if fuel.contains(&stack.kind.id) {
            powder += 1;
        } else if star.contains(&stack.kind.id) {
            if let Some(explosion) = components(stack).get(EXPLOSION) {
                explosions.push(explosion.clone());
            }
        } else {
            return None;
        }
        if shells > 1 || powder > 3 {
            return None;
        }
    }
    if shells != 1 || powder == 0 {
        return None;
    }
    let fireworks = NbtCompound::new()
        .with("flight_duration", Nbt::Byte(powder))
        .with("explosions", list(explosions));
    let mut kept = NbtCompound::new();
    kept.insert("minecraft:fireworks", Nbt::Compound(fireworks));
    with(result, *count, 0, &kept).map(Made::from)
}

pub(super) fn star(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Star {
        shapes,
        trail,
        twinkle,
        fuel,
        dye,
        result,
    } = recipe
    else {
        return None;
    };
    let (mut trails, mut twinkles, mut powder) = (0, 0, 0);
    let mut shape = None;
    let mut colors = Vec::new();
    for &(_, stack) in items {
        let id = stack.kind.id;
        if twinkle.contains(&id) {
            twinkles += 1;
        } else if trail.contains(&id) {
            trails += 1;
        } else if fuel.contains(&id) {
            powder += 1;
        } else if dye.contains(&id) && stack.kind.dye.is_some() {
            colors.push(color(stack)?);
        } else {
            let found = shapes.iter().find(|s| s.1.contains(&id))?.0;
            if shape.replace(found).is_some() {
                return None;
            }
        }
    }
    if powder != 1 || colors.is_empty() || trails > 1 || twinkles > 1 {
        return None;
    }
    let shape = Nbt::String(shape.unwrap_or("small_ball").to_owned());
    let explosion = NbtCompound::new()
        .with("shape", shape)
        .with("colors", list(colors))
        .with("has_trail", Nbt::Byte(trails))
        .with("has_twinkle", Nbt::Byte(twinkles));
    let mut kept = NbtCompound::new();
    kept.insert(EXPLOSION, Nbt::Compound(explosion));
    with(result, 1, 0, &kept).map(Made::from)
}

pub(super) fn fade(recipe: &Special, items: &Placed<'_>) -> Option<Made> {
    let Special::Fade {
        target,
        dye,
        result,
    } = recipe
    else {
        return None;
    };
    let mut found = None;
    let mut colors = Vec::new();
    for &(_, stack) in items {
        if dye.contains(&stack.kind.id) && stack.kind.dye.is_some() {
            colors.push(color(stack)?);
        } else if target.contains(&stack.kind.id) {
            if found.replace(stack).is_some() {
                return None;
            }
        } else {
            return None;
        }
    }
    let found = found.filter(|_| !colors.is_empty())?;
    let mut kept = components(found);
    let mut explosion = kept
        .get(EXPLOSION)
        .and_then(Nbt::as_compound)
        .cloned()
        .unwrap_or_else(|| {
            NbtCompound::new().with("shape", Nbt::String("small_ball".to_owned()))
        });
    explosion.insert("fade_colors", list(colors));
    kept.insert(EXPLOSION, Nbt::Compound(explosion));
    with(result, 1, found.damage, &kept).map(Made::from)
}
