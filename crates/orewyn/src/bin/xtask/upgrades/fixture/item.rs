//! Item stacks and text in the command syntax of each era.

use super::Era;

/// An item stack with the data that upgrades move around.
#[derive(Default, Clone)]
pub struct Item {
    pub id: &'static str,
    pub count: u32,
    pub name: Option<&'static str>,
    pub enchantments: Vec<(&'static str, u32)>,
    /// Enchantments that a book stores.
    pub stored: Vec<(&'static str, u32)>,
    /// The items inside a shulker box.
    pub contents: Vec<Item>,
    pub damage: Option<u32>,
    pub color: Option<u32>,
    pub potion: Option<&'static str>,
    /// Title, author and one page of a written book.
    pub book: Option<[&'static str; 3]>,
}

impl Item {
    pub fn new(id: &'static str, count: u32) -> Self {
        Self {
            id,
            count,
            ..Self::default()
        }
    }

    /// `{id:...,...}`, with `Slot` if it lies in a container.
    pub fn snbt(&self, era: Era, slot: Option<usize>) -> String {
        let slot = slot.map_or(String::new(), |s| format!("Slot:{s}b,"));
        let id = self.id;
        let (count, key, data) = if era.components() {
            (
                format!("count:{}", self.count),
                "components",
                self.components(era),
            )
        } else {
            (format!("Count:{}b", self.count), "tag", self.tag(era))
        };
        let data = if data.is_empty() {
            String::new()
        } else {
            format!(",{key}:{{{}}}", data.join(","))
        };
        format!("{{{slot}id:\"minecraft:{id}\",{count}{data}}}")
    }

    /// The item tag, before 1.20.5.
    fn tag(&self, era: Era) -> Vec<String> {
        let mut out = Vec::new();
        let mut display = Vec::new();
        if let Some(name) = self.name {
            display.push(format!("Name:{}", era.text(name)));
        }
        if let Some(color) = self.color {
            display.push(format!("color:{color}"));
        }
        if !display.is_empty() {
            out.push(format!("display:{{{}}}", display.join(",")));
        }
        for (key, list) in [
            ("Enchantments", &self.enchantments),
            ("StoredEnchantments", &self.stored),
        ] {
            let list: Vec<String> = list
                .iter()
                .map(|(id, lvl)| format!("{{id:\"minecraft:{id}\",lvl:{lvl}s}}"))
                .collect();
            if !list.is_empty() {
                out.push(format!("{key}:[{}]", list.join(",")));
            }
        }
        if !self.contents.is_empty() {
            let items = items(era, &self.contents);
            out.push(format!("BlockEntityTag:{{Items:{items}}}"));
        }
        if let Some(damage) = self.damage {
            out.push(format!("Damage:{damage}"));
        }
        if let Some(potion) = self.potion {
            out.push(format!("Potion:\"minecraft:{potion}\""));
        }
        if let Some([title, author, page]) = self.book {
            out.push(format!(
                "title:\"{title}\",author:\"{author}\",pages:[{}]",
                era.text(page)
            ));
        }
        out
    }

    /// The item components, from 1.20.5 on.
    fn components(&self, era: Era) -> Vec<String> {
        let mut out = Vec::new();
        let mut add = |name: &str, value: String| out.push(format!("\"minecraft:{name}\":{value}"));
        if let Some(name) = self.name {
            add("custom_name", era.text(name));
        }
        if let Some(color) = self.color {
            add("dyed_color", color.to_string());
        }
        for (key, list) in [
            ("enchantments", &self.enchantments),
            ("stored_enchantments", &self.stored),
        ] {
            let list: Vec<String> = list
                .iter()
                .map(|(id, lvl)| format!("\"minecraft:{id}\":{lvl}"))
                .collect();
            if !list.is_empty() {
                let map = format!("{{{}}}", list.join(","));
                let map = if era.text_is_snbt() {
                    map
                } else {
                    format!("{{levels:{map}}}")
                };
                add(key, map);
            }
        }
        if !self.contents.is_empty() {
            let slots: Vec<String> = self
                .contents
                .iter()
                .enumerate()
                .map(|(i, item)| format!("{{slot:{i},item:{}}}", item.snbt(era, None)))
                .collect();
            add("container", format!("[{}]", slots.join(",")));
        }
        if let Some(damage) = self.damage {
            add("damage", damage.to_string());
        }
        if let Some(potion) = self.potion {
            add(
                "potion_contents",
                format!("{{potion:\"minecraft:{potion}\"}}"),
            );
        }
        if let Some([title, author, page]) = self.book {
            let page = era.text(page);
            add(
                "written_book_content",
                format!("{{title:\"{title}\",author:\"{author}\",pages:[{page}]}}"),
            );
        }
        out
    }
}

/// `[{Slot:0b,...},...]`, the `Items` of a container.
pub fn items(era: Era, list: &[Item]) -> String {
    let list: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(slot, item)| item.snbt(era, Some(slot)))
        .collect();
    format!("[{}]", list.join(","))
}
