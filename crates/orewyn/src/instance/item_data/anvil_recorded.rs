//! Every case of `tests/vanilla/anvil`, compared with what vanilla's anvil made of it.

use std::path::PathBuf;

use orewyn_shared::world::anvil::AnvilBook;
use serde_json::{Value, json};

use crate::kernel::anvil::{Inputs, forge};
use crate::model::item::{ItemData, ItemStack};

fn stack(data: &ItemData, spec: &Value) -> Option<ItemStack> {
    let format = data.format.as_ref().unwrap();
    let components = spec.get("components").unwrap_or(&Value::Null);
    let components = if components.is_null() {
        "{}".to_owned()
    } else {
        components.to_string()
    };
    let count = i32::try_from(spec.get("count")?.as_i64()?).ok()?;
    let id = spec.get("id")?.as_str()?;
    Some(
        format
            .loot_stack(&data.table, id, count, &components)
            .unwrap(),
    )
}

/// A stack as the recordings write it.
fn written(data: &ItemData, stack: &ItemStack) -> Value {
    let components = data.format.as_ref().unwrap().components_json(stack);
    let components: Value = serde_json::from_str(&components).unwrap();
    let mut out = json!({"id": stack.kind.name, "count": stack.count});
    if components != json!({}) {
        out["components"] = components;
    }
    out
}

#[test]
fn every_case_matches_vanilla() {
    let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let ids = crate::instance::vanilla::items(&data_dir).unwrap();
    let data = super::load_vanilla(&data_dir, &ids).unwrap();
    let book = {
        let version = data_dir.join(crate::version::VERSION_NAME);
        let content = orewyn_datapack::Content::vanilla(&version).unwrap();
        crate::instance::vanilla::loot(&data_dir, &std::sync::Arc::new(content))
    };
    let book: &dyn AnvilBook = book.as_ref();
    let recordings = include_str!("../../../tests/vanilla/anvil/recordings/anvil.json");
    let recordings: Value = serde_json::from_str(recordings).unwrap();
    let cases = recordings["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let spec = &case["spec"];
        let input = stack(&data, &spec["input"]).unwrap();
        let addition = stack(&data, &spec["addition"]);
        let on = Inputs {
            input: &input,
            addition: addition.as_ref(),
            name: spec["typed"].as_str().unwrap(),
            creative: spec["creative"].as_bool().unwrap(),
        };
        let format = data.format.as_deref().unwrap();
        let made = forge(format, Some(book), on);
        let got = made.result.as_ref();
        let materials = got.map_or(0, |_| made.materials);
        let answer = json!({
            "spec": spec,
            "cost": made.cost,
            "result": got.map(|s| written(&data, s)),
            "materials": materials,
            "only_rename": got.is_some() && made.only_rename,
        });
        assert_eq!(&answer, case, "{}", spec["name"]);
    }
}
