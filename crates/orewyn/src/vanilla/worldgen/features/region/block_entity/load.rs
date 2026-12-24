//! What vanilla makes of a template's block entity NBT: `loadAdditional` reads the fields it
//! knows and saving writes them in its own types.

use orewyn_shared::world::{Compound, Tag};

/// The number `value` in the tag type that `like` has.
fn retyped(value: &Tag, like: &Tag) -> Tag {
    let number = match value {
        Tag::Byte(v) => i64::from(*v),
        Tag::Short(v) => i64::from(*v),
        Tag::Int(v) => i64::from(*v),
        Tag::Long(v) => *v,
        _ => return value.clone(),
    };
    match like {
        Tag::Byte(_) => i8::try_from(number).map(Tag::Byte).ok(),
        Tag::Short(_) => i16::try_from(number).map(Tag::Short).ok(),
        Tag::Int(_) => i32::try_from(number).map(Tag::Int).ok(),
        Tag::Long(_) => Some(Tag::Long(number)),
        _ => None,
    }
    .unwrap_or_else(|| value.clone())
}

/// A text component that is only its text saves as a string.
fn plain_text(tag: &mut Tag) {
    if let Tag::Compound(c) = tag
        && c.len() == 1
        && let Some(Tag::String(text)) = c.get("text")
    {
        *tag = Tag::String(text.clone());
    }
}

/// The fields of a vault's `config` that hold `VaultConfig.DEFAULT`.
fn drop_vault_defaults(config: &mut Compound) {
    let reward = "minecraft:chests/trial_chambers/reward";
    if matches!(config.get("loot_table"), Some(Tag::String(table)) if table == reward) {
        config.remove("loot_table");
    }
    for (key, fallback) in [("activation_range", 4.0), ("deactivation_range", 4.5)] {
        if matches!(config.get(key), Some(Tag::Double(d)) if (d - fallback).abs() < f64::EPSILON) {
            config.remove(key);
        }
    }
}

/// Lays `data` over `entity`, which is new, keeping the types of the fields it has, and then
/// applies what the classes do while loading and saving.
pub(super) fn load(entity: &mut Compound, data: &Compound, skip: &[&str]) {
    for (key, value) in data {
        if skip.contains(&key.as_str()) {
            continue;
        }
        let value = match entity.get(key) {
            Some(like) => retyped(value, like),
            None => value.clone(),
        };
        entity.insert(key.clone(), value);
    }
    // `RandomizableContainer.trySaveLootTable`: the table replaces the items, and a seed
    // without a table is not saved.
    if entity.contains_key("LootTable") {
        entity.remove("Items");
    } else {
        entity.remove("LootTableSeed");
    }
    // `BrewingStandBlockEntity.loadAdditional` reads other defaults than a new stand has.
    if matches!(entity.get("id"), Some(Tag::String(id)) if id == "minecraft:brewing_stand") {
        for (key, fallback) in [("total_brew_time", 400), ("total_fuel", 20)] {
            if !data.contains_key(key) {
                entity.insert(key.to_owned(), Tag::Int(fallback));
            }
        }
    }
    // `BannerBlockEntity.saveAdditional` omits an empty list of patterns.
    if matches!(entity.get("patterns"), Some(Tag::List(l)) if l.is_empty()) {
        entity.remove("patterns");
    }
    // `VaultConfig.CODEC` omits a field that equals the default.
    if let Some(Tag::Compound(config)) = entity.get_mut("config") {
        drop_vault_defaults(config);
    }
    for side in ["front_text", "back_text"] {
        if let Some(Tag::Compound(text)) = entity.get_mut(side) {
            sign_text(text);
        }
    }
}

/// `SignText`: plain lines are strings, and filtered lines that say the same are not saved.
fn sign_text(text: &mut Compound) {
    for key in ["messages", "filtered_messages"] {
        if let Some(Tag::List(lines)) = text.get_mut(key) {
            lines.iter_mut().for_each(plain_text);
        }
    }
    if text.get("filtered_messages") == text.get("messages") {
        text.remove("filtered_messages");
    }
}

#[cfg(test)]
mod tests {
    use super::{Compound, Tag, load};

    fn compound(entries: &[(&str, Tag)]) -> Compound {
        entries
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect()
    }

    #[test]
    fn template_data_loads_in_vanillas_types_and_shape() {
        let stand = ("id", Tag::String("minecraft:brewing_stand".into()));
        let mut entity = compound(&[
            stand,
            ("BrewTime", Tag::Int(0)),
            ("Items", Tag::List(vec![])),
        ]);
        let data = compound(&[
            ("BrewTime", Tag::Short(3)),
            ("LootTableSeed", Tag::Long(7)),
            ("patterns", Tag::List(vec![])),
        ]);
        load(&mut entity, &data, &[]);
        assert_eq!(entity.get("BrewTime"), Some(&Tag::Int(3)));
        assert_eq!(entity.get("total_brew_time"), Some(&Tag::Int(400)));
        assert!(entity.contains_key("Items"));
        assert!(!entity.contains_key("LootTableSeed") && !entity.contains_key("patterns"));
    }

    #[test]
    fn a_vault_omits_the_config_that_is_the_default() {
        let config = compound(&[
            (
                "loot_table",
                Tag::String("minecraft:chests/trial_chambers/reward".into()),
            ),
            ("activation_range", Tag::Double(4.0)),
            ("deactivation_range", Tag::Double(5.0)),
        ]);
        let mut entity = compound(&[("config", Tag::Compound(compound(&[])))]);
        load(
            &mut entity,
            &compound(&[("config", Tag::Compound(config))]),
            &[],
        );
        let want = Tag::Compound(compound(&[("deactivation_range", Tag::Double(5.0))]));
        assert_eq!(entity.get("config"), Some(&want));
    }

    #[test]
    fn a_loot_table_replaces_the_items_and_sign_lines_become_strings() {
        let line = Tag::Compound(compound(&[("text", Tag::String("a".into()))]));
        let lines = Tag::List(vec![line]);
        let text = compound(&[("messages", lines.clone()), ("filtered_messages", lines)]);
        let mut entity = compound(&[("Items", Tag::List(vec![]))]);
        let data = compound(&[
            ("LootTable", Tag::String("t".into())),
            ("front_text", Tag::Compound(text)),
        ]);
        load(&mut entity, &data, &[]);
        assert!(!entity.contains_key("Items"));
        let want = Tag::List(vec![Tag::String("a".into())]);
        assert!(
            matches!(entity.get("front_text"), Some(Tag::Compound(c)) if c.get("messages") == Some(&want) && !c.contains_key("filtered_messages"))
        );
    }
}
