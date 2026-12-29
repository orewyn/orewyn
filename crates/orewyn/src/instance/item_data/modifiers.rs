//! The default `attribute_modifiers` of an item, from its report.

use anyhow::Context as _;
use serde_json::Value;

use crate::model::item::ItemModifier;
use crate::model::{AttributeModifier, Operation};

fn entry(value: &Value) -> anyhow::Result<ItemModifier> {
    let text = |key: &str| value.get(key).and_then(Value::as_str);
    let short = |id: &str| id.strip_prefix("minecraft:").unwrap_or(id).to_owned();
    let operation = match text("operation").context("a modifier has no operation")? {
        "add_value" => Operation::AddValue,
        "add_multiplied_base" => Operation::AddMultipliedBase,
        "add_multiplied_total" => Operation::AddMultipliedTotal,
        other => anyhow::bail!("`{other}` is no modifier operation"),
    };
    let modifier = AttributeModifier {
        id: short(text("id").context("a modifier has no ID")?),
        amount: value
            .get("amount")
            .and_then(Value::as_f64)
            .context("a modifier has no amount")?,
        operation,
    };
    Ok(ItemModifier {
        attribute: short(text("type").context("a modifier has no attribute")?),
        // The reports leave out the default.
        slot: text("slot").unwrap_or("any").to_owned(),
        modifier,
    })
}

pub(super) fn of(components: &Value) -> anyhow::Result<Vec<ItemModifier>> {
    let list = components.get("minecraft:attribute_modifiers");
    let list = list.and_then(Value::as_array);
    list.into_iter().flatten().map(entry).collect()
}
