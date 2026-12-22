//! Block states and biomes as Polar writes them: text such as `minecraft:oak_log[axis=y]`.

use loam_world::{BiomeRegistry, BlockRegistry};

fn namespaced(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// The state ID of a palette entry. Properties that the text leaves out keep their default.
pub fn block_id(blocks: &BlockRegistry, text: &str) -> Result<u32, String> {
    let unknown = || format!("unknown block state `{text}`");
    let (name, given) = match text.split_once('[') {
        Some((name, rest)) => (name, rest.strip_suffix(']').ok_or_else(unknown)?),
        None => (text, ""),
    };
    let name = namespaced(name);
    let default = blocks.state_id(&name, &[]).ok_or_else(unknown)?;
    if given.is_empty() {
        return Ok(default);
    }
    let defaults = &blocks.state(default).ok_or_else(unknown)?.properties;
    let mut properties: Vec<(&str, &str)> = defaults
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    for pair in given.split(',') {
        let (key, value) = pair.split_once('=').ok_or_else(unknown)?;
        let slot = properties.iter_mut().find(|(k, _)| *k == key);
        slot.ok_or_else(unknown)?.1 = value;
    }
    blocks.state_id(&name, &properties).ok_or_else(unknown)
}

/// The text of a block state, with every property.
pub fn block_text(blocks: &BlockRegistry, id: u32) -> Result<String, String> {
    let unknown = || format!("block state {id} is not in the registry");
    let state = blocks.state(id).ok_or_else(unknown)?;
    let name = blocks.block_name(id).ok_or_else(unknown)?;
    if state.properties.is_empty() {
        return Ok(name.to_owned());
    }
    let properties: Vec<String> = state
        .properties
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    Ok(format!("{name}[{}]", properties.join(",")))
}

pub fn biome_id(biomes: &BiomeRegistry, name: &str) -> Result<u32, String> {
    biomes
        .id(&namespaced(name))
        .ok_or_else(|| format!("unknown biome `{name}`"))
}

pub fn biome_text(biomes: &BiomeRegistry, id: u32) -> Result<String, String> {
    biomes
        .name(id)
        .map(str::to_owned)
        .ok_or_else(|| format!("biome {id} is not in the registry"))
}
