//! 1.21.2: the eating part of `minecraft:food` moves to `minecraft:consumable`.

use crate::protocol::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{compound, list, list_at, text_tag};
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    item: Some(item),
    ..Fixer::new(4059, "consumable component")
};

fn float(tag: Option<&Nbt>, default: f32) -> f32 {
    match tag {
        Some(Nbt::Float(v)) => *v,
        _ => default,
    }
}

fn effect(old: &NbtCompound) -> Nbt {
    let effects: Vec<Nbt> = old.get("effect").cloned().into_iter().collect();
    compound([
        ("type", text_tag("minecraft:apply_effects")),
        ("effects", list(effects)),
        (
            "probability",
            Nbt::Float(float(old.get("probability"), 1.0)),
        ),
    ])
}

fn item(c: &mut NbtCompound) -> Result<(), FixError> {
    child(c, "components", |m| {
        let Some(Nbt::Compound(mut food)) = m.get("minecraft:food").cloned() else {
            return Ok(());
        };
        let seconds = float(food.remove("eat_seconds").as_ref(), 1.6);
        let effects = list_at(&food, "effects").unwrap_or_default().iter();
        let effects = effects.filter_map(Nbt::as_compound).map(effect).collect();
        food.remove("effects");
        if let Some(remainder) = food.remove("using_converts_to") {
            m.insert("minecraft:use_remainder", remainder);
        }
        m.insert("minecraft:food", Nbt::Compound(food));
        let consumable = compound([
            ("consume_seconds", Nbt::Float(seconds)),
            ("on_consume_effects", list(effects)),
        ]);
        m.insert("minecraft:consumable", consumable);
        Ok(())
    })
}
