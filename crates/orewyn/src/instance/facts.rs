//! The facts of blocks, items and biomes that `host:registry` answers with, from `data/vanilla`
//! ([ADR-0371](../../../docs/adr/ADR-0371-plugins-read-block-and-item-facts.md)).

mod components;
#[cfg(test)]
mod tests;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use orewyn_datapack::Content;
use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::facts::Facts;

use crate::instance::world_providers::biome_registry;
use crate::model::RegistrySync;
use crate::model::item::{ItemData, ItemKind};
use crate::vanilla::blocks::Data;
use crate::vanilla::worldgen::features::{Tags, flag};
use crate::version::VERSION_NAME;

/// The facts, read on the first use.
pub(crate) fn facts(
    data_dir: &Path,
    items: &Arc<ItemData>,
    registries: &RegistrySync,
    content: &Arc<Content>,
) -> Arc<dyn Facts> {
    let dir = data_dir.join(VERSION_NAME);
    Arc::new(VanillaFacts {
        components: components::Components::new(&dir, items, registries, content),
        dir,
        items: Arc::clone(items),
        content: Arc::clone(content),
        biomes: biome_registry(registries),
        read: OnceLock::new(),
    })
}

struct VanillaFacts {
    components: components::Components,
    dir: PathBuf,
    items: Arc<ItemData>,
    content: Arc<Content>,
    biomes: BiomeRegistry,
    read: OnceLock<Result<Read, String>>,
}

impl std::fmt::Debug for VanillaFacts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VanillaFacts")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

/// What the reports and tags say.
struct Read {
    blocks: Data,
    block_tags: Tags,
    item_tags: Tags,
}

impl VanillaFacts {
    fn read(&self) -> Result<&Read, String> {
        let read = self.read.get_or_init(|| {
            let tags = &self.content.tags;
            Ok(Read {
                blocks: Data::load(&self.dir, tags).map_err(|e| e.to_string())?,
                block_tags: Tags::of(tags, "block"),
                item_tags: Tags::of(tags, "item"),
            })
        });
        read.as_ref().map_err(Clone::clone)
    }

    /// The data, if `state` is a block state.
    fn state(&self, state: u32) -> Result<&Read, String> {
        let read = self.read()?;
        if (state as usize) < read.blocks.states.len() {
            Ok(read)
        } else {
            Err(format!("no block state {state}"))
        }
    }

    /// The name of a biome ID.
    fn biome_at(&self, id: u32) -> Result<&str, String> {
        self.biomes.name(id).ok_or_else(|| format!("no biome {id}"))
    }

    fn item_kind(&self, name: &str) -> Result<&ItemKind, String> {
        let kind = self.items.table.get(name);
        kind.map(AsRef::as_ref)
            .ok_or_else(|| format!("no item `{name}`"))
    }

    /// The tags of a registry, if it has the tag.
    fn tags(&self, registry: &str, tag: &str) -> Result<&Tags, String> {
        let read = self.read()?;
        let tags = match registry {
            "block" => &read.block_tags,
            "item" => &read.item_tags,
            other => return Err(format!("no tags of `{other}`: ask for `block` or `item`")),
        };
        let short = tag.strip_prefix("minecraft:").unwrap_or(tag);
        if tags.all().any(|(name, _)| name == short) {
            Ok(tags)
        } else {
            Err(format!("no {registry} tag `{tag}`"))
        }
    }
}

/// A name with its namespace; `minecraft:` when it has none.
fn namespaced(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

impl Facts for VanillaFacts {
    fn load(&self) -> Result<(), String> {
        self.read().map(|_| ())
    }

    fn block(&self, state: u32) -> Result<String, String> {
        let data = &self.state(state)?.blocks;
        let traits = data.traits(state);
        let light = data.light.get(data.light.class(state));
        let [color, surface] = data.map_colors(state);
        Ok(format!(
            "solid={}\nfull-cube={}\nreplaceable={}\nair={}\nliquid={}\nrequires-tool={}\n\
             hardness={}\nlight-emission={}\nlight-opacity={}\n\
             map-color={color}\nfluid-map-color={surface}",
            traits.blocks_motion,
            traits.full_cube,
            traits.replaceable,
            data.states.has(state, flag::AIR),
            traits.fluid,
            traits.needs_tool,
            traits.hardness,
            light.emission,
            light.dampening,
        ))
    }

    fn rainy(&self, biome: &str, pos: [i32; 3]) -> bool {
        self.read().is_ok_and(|r| r.blocks.rainy(biome, pos))
    }

    fn item(&self, name: &str) -> Result<String, String> {
        let kind = self.item_kind(name)?;
        let mut out = format!(
            "max-stack={}\nmax-damage={}",
            kind.max_stack, kind.max_damage
        );
        if let Some(food) = kind.food {
            // Writing to a `String` cannot fail.
            let _ = write!(
                out,
                "\nfood-nutrition={}\nfood-saturation={}\nfood-always-eat={}",
                food.nutrition, food.saturation, food.always_eat
            );
        }
        Ok(out)
    }

    fn tag(&self, registry: &str, tag: &str) -> Result<String, String> {
        Ok(self.tags(registry, tag)?.members(tag).join("\n"))
    }

    fn tagged(&self, registry: &str, tag: &str, member: &str) -> Result<bool, String> {
        let tags = self.tags(registry, tag)?;
        let name = member.split_once('[').map_or(member, |m| m.0);
        let name = namespaced(name);
        if registry == "item" {
            self.item_kind(&name)?;
        } else if self.read()?.blocks.states.default_state(&name).is_none() {
            return Err(format!("no block `{name}`"));
        }
        Ok(tags.contains(tag, &name))
    }

    fn correct_tool(&self, item: &str, state: u32) -> Result<bool, String> {
        let data = &self.state(state)?.blocks;
        let tool = if item.is_empty() {
            None
        } else {
            self.item_kind(item)?.tool.as_ref()
        };
        Ok(!data.traits(state).needs_tool
            || tool.is_some_and(|t| t.against(data.states.name(state)).1))
    }

    fn with_property(&self, state: u32, property: &str, value: &str) -> Result<u32, String> {
        let states = &self.state(state)?.blocks.states;
        let block = states.name(state);
        let now = states
            .get(state, property)
            .ok_or_else(|| format!("{block} has no property `{property}`"))?;
        if now == value {
            return Ok(state);
        }
        let changed = states.with(state, property, value);
        if changed == state {
            return Err(format!("`{property}` of {block} cannot be `{value}`"));
        }
        Ok(changed)
    }

    fn biome_id(&self, name: &str) -> Result<u32, String> {
        self.biomes
            .id(&namespaced(name))
            .ok_or_else(|| format!("no biome `{name}`"))
    }

    fn biome_name(&self, id: u32) -> Result<String, String> {
        self.biome_at(id).map(str::to_owned)
    }

    fn biome_climate(&self, id: u32) -> Result<String, String> {
        let name = self.biome_at(id)?;
        let data = &self.read()?.blocks;
        let climate = data
            .biome_climates
            .get(name)
            .ok_or_else(|| format!("no climate for biome `{name}`"))?;
        Ok(format!(
            "temperature={}\nfrozen={}\nprecipitation={}\nincreased-fire-burnout={}",
            climate.temperature.base(),
            climate.temperature.frozen(),
            climate.has_precipitation,
            data.humid_biomes.contains(name),
        ))
    }

    fn written_item(&self, text: &str) -> Result<Vec<u8>, String> {
        self.components.written(text)
    }

    fn item_matches(&self, predicate: &str, item: &[u8]) -> Result<bool, String> {
        self.components.matches(predicate, item)
    }
}
