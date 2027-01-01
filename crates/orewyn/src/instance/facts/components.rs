//! Items as commands write and test them: the component values of `give` and the predicates of
//! `clear`, over the default components of the item reports.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_datapack::Content;
use orewyn_shared::world::item_stacks::{self, Entry, Stack};

use crate::kernel::combat::Potion;
use crate::model::RegistrySync;
use crate::model::item::{
    ComponentRefusal, ComponentRules, ItemData, ItemPredicate, ItemStack, ItemView, Nbt,
    NbtCompound, PotionContents, PredicateData, read_items,
};

/// What matching and reading items needs.
pub(super) struct Components {
    dir: PathBuf,
    items: Arc<ItemData>,
    content: Arc<Content>,
    rules: Option<Arc<dyn ComponentRules>>,
    /// The entries of every registry, by its name without a namespace.
    registries: BTreeMap<String, BTreeSet<String>>,
    /// The default components read so far, by item.
    defaults: Mutex<BTreeMap<String, NbtCompound>>,
}

impl Components {
    pub(super) fn new(
        dir: &Path,
        items: &Arc<ItemData>,
        sync: &RegistrySync,
        content: &Arc<Content>,
    ) -> Self {
        let all = sync.builtin.iter().chain(&sync.registries);
        let registries = all.map(|(name, entries)| {
            let name = name.strip_prefix("minecraft:").unwrap_or(name);
            (name.to_owned(), entries.iter().cloned().collect())
        });
        Self {
            dir: dir.to_owned(),
            items: Arc::clone(items),
            content: Arc::clone(content),
            rules: rules(sync),
            registries: registries.collect(),
            defaults: Mutex::default(),
        }
    }

    pub(super) fn written(&self, text: &str) -> Result<Vec<u8>, String> {
        let stack = self.items.written(text, self.rules.as_deref())?;
        Ok(packed(&stack))
    }

    pub(super) fn matches(&self, predicate: &str, item: &[u8]) -> Result<bool, String> {
        let predicate = ItemPredicate::parse(predicate, self)?;
        if item.is_empty() {
            return Ok(false);
        }
        let entries = read_items(&self.items, item, None)?;
        let stack = entries.into_iter().find_map(|(_, stack)| stack);
        let view = stack.and_then(|s| ItemView::stored(&Nbt::Compound(s.to_nbt()), self));
        Ok(view.is_some_and(|view| predicate.matches(&view, self)))
    }

    /// The default components of an item, from its report.
    fn read_defaults(&self, item: &str) -> Option<NbtCompound> {
        let short = item.strip_prefix("minecraft:")?;
        let path = self.dir.join("reports/items").join(format!("{short}.json"));
        let report = std::fs::read(path).ok()?;
        let report: serde_json::Value = serde_json::from_slice(&report).ok()?;
        let format = self.items.format.as_ref()?;
        let written = format.json_components(&report.get("components")?.to_string())?;
        let mut stored = NbtCompound::new();
        for (name, value) in written.iter() {
            let value = self
                .component(name, value)
                .unwrap_or_else(|_| value.clone());
            stored.insert(name, value);
        }
        Some(stored)
    }
}

/// What reads component values; `None` without the Java protocol, which defines them.
#[cfg_attr(
    feature = "java",
    expect(clippy::unnecessary_wraps, reason = "none without the Java protocol")
)]
fn rules(sync: &RegistrySync) -> Option<Arc<dyn ComponentRules>> {
    #[cfg(feature = "java")]
    {
        Some(Arc::new(crate::edge::ComponentCodec::new(sync)))
    }
    #[cfg(not(feature = "java"))]
    {
        let _ = sync;
        None
    }
}

/// The stack as the one entry that a plugin reads.
fn packed(stack: &ItemStack) -> Vec<u8> {
    let mut out = Vec::new();
    let held = Stack {
        count: stack.count,
        item: &stack.kind.name,
        damage: stack.damage,
        components: &stack.components,
    };
    let entry = Entry {
        slot: 0,
        stack: Some(held),
    };
    item_stacks::write(&mut out, &entry);
    out
}

impl PredicateData for Components {
    fn exists(&self, registry: &str, name: &str) -> bool {
        if registry == "item" {
            return self.items.table.get(name).is_some();
        }
        self.registries
            .get(registry)
            .is_some_and(|r| r.contains(name))
    }

    fn tag(&self, registry: &str, tag: &str) -> Option<Vec<String>> {
        let short = |name: &str| name.strip_prefix("minecraft:").unwrap_or(name).to_owned();
        let wanted = short(tag);
        let mut tags = self.content.tags.of(registry);
        let found = tags.find(|(name, _)| short(name) == wanted);
        found.map(|(_, members)| members.iter().map(ToString::to_string).collect())
    }

    fn defaults(&self, item: &str) -> Option<NbtCompound> {
        // An item inside a container is a name that a plugin wrote: only a known one names a file.
        self.items.table.get(item)?;
        let lock = || self.defaults.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = lock().get(item) {
            return Some(known.clone());
        }
        let read = self.read_defaults(item)?;
        lock().insert(item.to_owned(), read.clone());
        Some(read)
    }

    fn component(&self, name: &str, value: &Nbt) -> Result<Nbt, ComponentRefusal> {
        match &self.rules {
            Some(rules) => rules.read(name, value),
            None => Ok(value.clone()),
        }
    }

    fn potion_effects(&self, potion: &str) -> Vec<Nbt> {
        let contents = PotionContents {
            potion: Some(potion.to_owned()),
            ..PotionContents::default()
        };
        let effects = Potion::of(contents, 1.0).effects.into_iter();
        effects
            .map(|e| {
                let effect = NbtCompound::new()
                    .with("id", Nbt::String(format!("minecraft:{}", e.effect.name())))
                    .with("amplifier", Nbt::Int(e.amplifier.into()))
                    .with("duration", Nbt::Int(e.duration))
                    .with("ambient", Nbt::Byte(e.ambient.into()))
                    .with("show_particles", Nbt::Byte(e.particles.into()));
                Nbt::Compound(effect)
            })
            .collect()
    }
}
