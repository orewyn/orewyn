//! Processor lists of data packs, on any text, for the fuzz target and the property test.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use serde_json::{Value, json};

use super::heightmap::HeightPredicates;
use super::library::Library;
use super::region::Shared;
use super::registry::{StateRegistry, flag};
use super::tags::Tags;
use super::template::parse_processors;
use crate::vanilla::worldgen::data::{DataError, WorldgenData};

/// A library of three blocks over a folder that holds nothing.
static LIBRARY: LazyLock<Result<Library, DataError>> = LazyLock::new(library);

fn library() -> Result<Library, DataError> {
    let block = |id| json!({"states": [{"id": id, "default": true}]});
    let report = json!({
        "minecraft:air": block(0),
        "minecraft:lava": block(1),
        "minecraft:stone": {
            "properties": {"axis": ["x", "y"]},
            "states": [
                {"id": 2, "properties": {"axis": "x"}},
                {"id": 3, "properties": {"axis": "y"}, "default": true},
            ],
        },
    });
    let flags = json!([flag::AIR, flag::LAVA, 0, 0]);
    let report = serde_json::from_value(report).map_err(|source| {
        let path = "blocks.json".into();
        DataError::Parse { path, source }
    })?;
    let registry = StateRegistry::from_reports(report, &flags, &Value::Null, &Value::Null)?;
    let nowhere = Path::new("/nonexistent/orewyn-fuzz");
    let blocks = Tags::of(&orewyn_datapack::Tags::default(), "block");
    let shared = Shared {
        heights: HeightPredicates::new(&registry, &blocks),
        fluids: Tags::of(&orewyn_datapack::Tags::default(), "fluid"),
        registry: registry.into(),
        blocks,
    };
    Ok(Library::new(Arc::new(shared), WorldgenData::new(nowhere)))
}

/// Reads `text` as the processor list of a data pack; whether it was taken.
pub fn processor_list(text: &str) -> bool {
    let (Ok(library), Ok(json)) = (LIBRARY.as_ref(), serde_json::from_str(text)) else {
        return false;
    };
    parse_processors(library, &json).is_ok()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::processor_list;

    #[test]
    fn a_list_is_taken() {
        assert!(processor_list(
            r#"{"processors":[{"processor_type":"minecraft:rule","rules":[{
                "input_predicate":{"predicate_type":"minecraft:block_match","block":"minecraft:stone"},
                "location_predicate":{"predicate_type":"minecraft:always_true"},
                "output_state":{"Name":"minecraft:stone","Properties":{"axis":"x"}}}]}]}"#
        ));
    }

    proptest! {
        #[test]
        fn any_processor_list_is_read_or_refused(
            text in any::<String>(),
            kind in "block_rot|protected_blocks|rule|capped|block_age|lava_submerged_block|x",
            key in "integrity|rottable_blocks|value|rules|delegate|limit|mossiness",
            value in r#"-?[0-9]{1,19}|"[a-z_:#]{0,20}"|\[\]|\{\}|\[\{\}\]|\{"processor_type":"capped"\}|null"#,
            field in "input_predicate|location_predicate|position_predicate|output_state|block_entity_modifier",
        ) {
            processor_list(&text);
            processor_list(&format!(
                r#"{{"processors":[{{"processor_type":"{kind}","{key}":{value}}}]}}"#
            ));
            processor_list(&format!(
                r#"{{"processors":[{{"processor_type":"rule","rules":[{{"{field}":{value}}}]}}]}}"#
            ));
        }
    }
}
