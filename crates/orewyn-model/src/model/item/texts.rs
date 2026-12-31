//! The texts on a stack that a player could have written
//! ([ADR-3523](../../../../../docs/adr/ADR-3523-plugins-check-the-texts-of-creative-items.md)).

use crate::wire::{Nbt, NbtCompound};

use super::ItemStack;

/// The keys whose values are text: of item components, and of the entity, block entity and
/// hover data inside them.
const TEXT_KEYS: [&str; 15] = [
    "custom_name",
    "item_name",
    "lore",
    "writable_book_content",
    "written_book_content",
    "sign_text_front",
    "sign_text_back",
    "CustomName",
    "text",
    "messages",
    "filtered_messages",
    "description",
    "translation_key",
    "display",
    "Command",
];

/// The keys of a text component that say how it looks or what it is, not what it says.
const STYLE_KEYS: [&str; 11] = [
    "type",
    "color",
    "font",
    "shadow_color",
    "action",
    "id",
    "uuid",
    "atlas",
    "sprite",
    "object",
    "source",
];

impl ItemStack {
    /// Every text on the stack that a player could have written, also inside containers,
    /// bundles and the data of the entity or block that it makes. The order is that of the
    /// stored components, which is by key, so equal stacks list equal texts. Empty texts are left
    /// out.
    #[must_use]
    pub fn texts(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Ok(components) = NbtCompound::decode_stored(&mut &*self.components) {
            search(&Nbt::Compound(components), &mut out);
        }
        out
    }
}

/// Looks for the keys that hold text. `keeps_components` bounds the depth.
fn search(nbt: &Nbt, out: &mut Vec<String>) {
    match nbt {
        Nbt::Compound(compound) => {
            for (key, value) in compound.iter() {
                let key = key.strip_prefix("minecraft:").unwrap_or(key);
                if TEXT_KEYS.contains(&key) {
                    strings(value, out);
                } else if key == "profile" {
                    head_name(value, out);
                } else if key != "custom_data" {
                    // A plugin's own data, which no client shows.
                    search(value, out);
                }
            }
        }
        Nbt::List(list) => list.items().iter().for_each(|item| search(item, out)),
        _ => {}
    }
}

/// The name of a player head; the rest of the profile is its skin.
fn head_name(profile: &Nbt, out: &mut Vec<String>) {
    match profile.as_compound() {
        Some(parts) => parts.get("name").into_iter().for_each(|n| strings(n, out)),
        None => strings(profile, out),
    }
}

/// Every string of a text, however it is built: parts, translation keys and their
/// arguments, hover texts and click values.
fn strings(nbt: &Nbt, out: &mut Vec<String>) {
    match nbt {
        Nbt::String(s) if !s.is_empty() => out.push(s.clone()),
        Nbt::List(list) => list.items().iter().for_each(|item| strings(item, out)),
        Nbt::Compound(compound) => {
            for (key, value) in compound.iter() {
                if key == "components" {
                    // The item that a hover shows.
                    search(value, out);
                } else if !STYLE_KEYS.contains(&key) {
                    strings(value, out);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use crate::model::command::snbt_tag;

    use super::*;

    fn texts(components: &str) -> Vec<String> {
        let mut out = Vec::new();
        search(&snbt_tag(components).unwrap(), &mut out);
        out
    }

    #[test]
    fn names_lore_and_books_are_texts() {
        let components = concat!(
            "{'minecraft:custom_name':{text:'a',color:'red',extra:[{translate:'b',with:['c']}]},",
            "'minecraft:lore':['d',{text:'',hover_event:{action:'show_text',value:'e'}}],",
            "'minecraft:written_book_content':{title:{raw:'f'},author:'g',pages:[{raw:'h'}]},",
            "'minecraft:writable_book_content':{pages:[{raw:'i'}]}}"
        );
        let mut found = texts(components);
        found.sort();
        assert_eq!(found, ["a", "b", "c", "d", "e", "f", "g", "h", "i"]);
    }

    #[test]
    fn texts_inside_containers_and_entity_data_are_found() {
        let components = concat!(
            "{'minecraft:container':[{slot:0,item:{id:'minecraft:stick',count:1,",
            "components:{'minecraft:bundle_contents':[{id:'minecraft:stick',count:1,",
            "components:{'minecraft:custom_name':'deep'}}]}}}],",
            "'minecraft:block_entity_data':{id:'minecraft:sign',",
            "front_text:{messages:['line','','',''],color:'black'}},",
            "'minecraft:entity_data':{id:'minecraft:pig',CustomName:'pig'},",
            "'minecraft:profile':{name:'head',properties:[{name:'textures',value:'x'}]}}"
        );
        let mut found = texts(components);
        found.sort();
        assert_eq!(found, ["deep", "head", "line", "pig"]);
    }

    #[test]
    fn a_stack_of_a_builder_has_none() {
        let components = concat!(
            "{'minecraft:enchantments':{'minecraft:sharpness':1},",
            "'minecraft:block_entity_data':{id:'minecraft:sign',",
            "front_text:{messages:['','','','']}},",
            "'minecraft:custom_data':{text:'kept by a plugin'},",
            "'minecraft:profile':{properties:[{name:'textures',value:'x'}]}}"
        );
        assert!(texts(components).is_empty());
    }
}
