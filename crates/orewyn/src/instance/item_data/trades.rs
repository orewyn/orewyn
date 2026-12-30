//! The trade sets of the data: `trade_set`, `villager_trade` and their tags.
//!
//! `ponytail:` a trade that runs a loot function, such as an enchanted book, dyed leather or a
//! map, is left out, so a set may draw fewer offers than vanilla's. Upgrade path: with the
//! loot engine ([#251](https://github.com/orewyn/orewyn/issues/251)).

use crate::instance::item_data::one_or_many;
use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context as _;
use serde_json::Value;

use super::{Tags, json, written};
use crate::model::item::{
    ContainerFormat, ItemStack, ItemTable, Offer, Trade, TradeBook, TradeFiles, TradeSet,
    TradeSetFile,
};

/// What vanilla takes where a trade does not say.
const MAX_USES: i64 = 4;
const XP: i64 = 1;

/// Reads the trade sets of every profession. `version` is the data of one game version.
pub(super) fn read(version: &Path) -> anyhow::Result<TradeFiles> {
    let data = version.join("data/minecraft");
    let mut sets = BTreeMap::new();
    let folder = data.join("trade_set");
    let jobs = std::fs::read_dir(&folder).with_context(|| {
        format!(
            "reading {}: run `cargo xtask extract-data`",
            folder.display()
        )
    })?;
    for job in jobs {
        let job = job?;
        let name = job.file_name().to_string_lossy().into_owned();
        // The wandering trader has sets of its own, not levels.
        for level in 1..=5_u32 {
            let path = job.path().join(format!("level_{level}.json"));
            if path.exists() {
                let set = set_file(&json(&path)?).with_context(|| path.display().to_string())?;
                sets.insert((name.clone(), level), set);
            }
        }
    }
    let mut trades = BTreeMap::new();
    read_trades(&data.join("villager_trade"), "", &mut trades)?;
    Ok(TradeFiles { sets, trades })
}

fn set_file(set: &Value) -> anyhow::Result<TradeSetFile> {
    let amount = set.get("amount").and_then(Value::as_u64);
    let amount = usize::try_from(amount.context("no amount")?)?;
    let trades = written(set.get("trades").context("no trades")?)?;
    Ok(TradeSetFile { amount, trades })
}

/// Adds the trades of `folder` and of the folders in it, whose names start with `prefix`.
fn read_trades(
    folder: &Path,
    prefix: &str,
    found: &mut BTreeMap<String, String>,
) -> anyhow::Result<()> {
    let entries =
        std::fs::read_dir(folder).with_context(|| format!("reading {}", folder.display()))?;
    for entry in entries {
        let path = entry?.path();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if path.is_dir() {
            read_trades(&path, &format!("{prefix}{file}/"), found)?;
        } else if let Some(name) = file.strip_suffix(".json") {
            found.insert(format!("{prefix}{name}"), json(&path)?.to_string());
        }
    }
    Ok(())
}

struct Reader<'a> {
    items: &'a ItemTable,
    format: &'a dyn ContainerFormat,
}

/// The offers of the sets, with the trades that their tags name.
pub(super) fn load(
    files: &TradeFiles,
    items: &ItemTable,
    tags: &orewyn_datapack::Tags,
    format: &dyn ContainerFormat,
) -> anyhow::Result<TradeBook> {
    let reader = Reader { items, format };
    let tags = Tags {
        all: tags,
        registry: "villager_trade",
    };
    let mut book = TradeBook::default();
    for (key, set) in &files.sets {
        let names = tags.resolve(set.trades.iter().map(String::as_str));
        let names = names.with_context(|| format!("the trade set {key:?}"))?;
        let mut trades = Vec::new();
        for name in names {
            let path = name.split_once(':').map_or(name.as_str(), |n| n.1);
            // A tag of a pack can name a trade that there is not.
            let Some(text) = files.trades.get(path) else {
                let file = format!("villager_trade/{path}.json");
                tracing::warn!(file.path = %file, "a trade is missing");
                continue;
            };
            let trade = serde_json::from_str(text).with_context(|| name.clone())?;
            trades.extend(reader.trade(&trade));
        }
        let amount = set.amount;
        book.0.insert(key.clone(), TradeSet { amount, trades });
    }
    Ok(book)
}

impl Reader<'_> {
    /// `None` for a trade that Orewyn can not give yet.
    fn trade(&self, trade: &Value) -> Option<Trade> {
        if trade.get("given_item_modifier").is_some() {
            return None;
        }
        let villager_types = match trade.get("merchant_predicate") {
            Some(p) => {
                let kind = p.get("predicate")?.get("minecraft:predicates")?;
                // One type, or a list of them.
                let types = kind.get("minecraft:villager/variant")?;
                let names = one_or_many(types)
                    .into_iter()
                    .map(|t| t.as_str().map(str::to_owned));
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
