//! The trade sets of the data: `trade_set`, `villager_trade` and their tags.
//!
//! `ponytail:` a trade that runs a loot function, such as an enchanted book, dyed leather or a
//! map, is left out, so a set may draw fewer offers than vanilla's. Upgrade path: with the
//! loot engine ([#251](https://github.com/orewyn/orewyn/issues/251)).

use std::path::Path;

use anyhow::Context as _;
use serde_json::Value;

use super::{Tags, json};
use crate::model::item::{
    ContainerFormat, ItemStack, ItemTable, Offer, Trade, TradeBook, TradeSet,
};

/// What vanilla takes where a trade does not say.
const MAX_USES: i64 = 4;
const XP: i64 = 1;

struct Reader<'a> {
    data: &'a Path,
    items: &'a ItemTable,
    tags: &'a orewyn_datapack::Tags,
    format: &'a dyn ContainerFormat,
}

/// Reads the trade sets of every profession. `version` is the data of one game version.
pub(super) fn load(
    version: &Path,
    items: &ItemTable,
    tags: &orewyn_datapack::Tags,
    format: &dyn ContainerFormat,
) -> anyhow::Result<TradeBook> {
    let data = version.join("data/minecraft");
    let reader = Reader {
        data: &data,
        items,
        tags,
        format,
    };
    let mut book = TradeBook::default();
    let sets = data.join("trade_set");
    let jobs = std::fs::read_dir(&sets)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", sets.display()))?;
    for job in jobs {
        let job = job?;
        let name = job.file_name().to_string_lossy().into_owned();
        // The wandering trader has sets of its own, not levels.
        for level in 1..=5 {
            let path = job.path().join(format!("level_{level}.json"));
            if path.exists() {
                let set = reader
                    .set(&json(&path)?)
                    .with_context(|| path.display().to_string())?;
                book.0.insert((name.clone(), level), set);
            }
        }
    }
    Ok(book)
}

impl Reader<'_> {
    fn set(&self, set: &Value) -> anyhow::Result<TradeSet> {
        let amount = set.get("amount").and_then(Value::as_u64);
        let amount = usize::try_from(amount.context("no amount")?)?;
        let tags = Tags {
            all: self.tags,
            registry: "villager_trade",
        };
        let names = tags.expand(set.get("trades").context("no trades")?)?;
        let mut trades = Vec::new();
        for name in names {
            let path = name.split_once(':').map_or(name.as_str(), |n| n.1);
            let file = self.data.join(format!("villager_trade/{path}.json"));
            // A tag of a pack can name a trade that there is not.
            if !file.is_file() {
                tracing::warn!(file.path = %file.display(), "a trade is missing");
                continue;
            }
            trades.extend(self.trade(&json(&file)?));
        }
        Ok(TradeSet { amount, trades })
    }

    /// `None` for a trade that orewyn can not give yet.
    fn trade(&self, trade: &Value) -> Option<Trade> {
        if trade.get("given_item_modifier").is_some() {
            return None;
        }
        let villager_types = match trade.get("merchant_predicate") {
            Some(p) => {
                let kind = p.get("predicate")?.get("minecraft:predicates")?;
                // One type, or a list of them.
                let types = kind.get("minecraft:villager/variant")?;
                let types = types
                    .as_array()
                    .map_or_else(|| vec![types], |a| a.iter().collect());
                let names = types.into_iter().map(|t| t.as_str().map(str::to_owned));
                names.collect::<Option<Vec<_>>>()?
            }
            None => Vec::new(),
        };
        let number = |key, or| trade.get(key).and_then(Value::as_i64).unwrap_or(or);
        let multiplier = trade.get("reputation_discount").and_then(Value::as_f64);
        let cost_b = match trade.get("additional_wants") {
            Some(cost) => Some(self.stack(cost)?),
            None => None,
        };
        #[allow(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
        let price_multiplier = multiplier.unwrap_or(0.0).max(0.0) as f32;
        let offer = Offer {
            cost: self.stack(trade.get("wants")?)?,
            cost_b,
            result: self.stack(trade.get("gives")?)?,
            uses: 0,
            max_uses: i32::try_from(number("max_uses", MAX_USES).max(1)).ok()?,
            reward_exp: true,
            xp: i32::try_from(number("xp", XP).max(0)).ok()?,
            special_price: 0,
            price_multiplier,
            demand: 0,
        };
        Some(Trade {
            offer,
            villager_types,
        })
    }

    fn stack(&self, stack: &Value) -> Option<ItemStack> {
        let id = stack.get("id")?.as_str()?;
        let count = stack.get("count").map_or(Some(1), Value::as_i64)?;
        let components = stack.get("components").map(Value::to_string);
        self.format.loot_stack(
            self.items,
            id,
            i32::try_from(count).ok()?,
            components.as_deref().unwrap_or("{}"),
        )
    }
}
