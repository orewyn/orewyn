//! Blocks as the observation log writes them.

use orewyn_shared::world::BlockRegistry;

/// The text of a block state: `name[k=v,...]`.
pub(crate) fn block_text(blocks: &BlockRegistry, id: u32) -> String {
    let name = blocks.block_name(id).unwrap_or("unknown");
    match blocks.state(id) {
        Some(s) if !s.properties.is_empty() => {
            let props: Vec<String> = s
                .properties
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            format!("{name}[{}]", props.join(","))
        }
        _ => name.to_owned(),
    }
}
