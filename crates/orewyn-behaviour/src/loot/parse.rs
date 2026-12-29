//! Reading tables, pools and entries.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::vanilla::loot::condition::{Condition, Predicates};
use crate::vanilla::loot::data::Registry;
use crate::vanilla::loot::entry::{Composite, Entry, Kind, Leaf, LootTable, Node, Pool};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::function::Function;
use crate::vanilla::loot::item::{Id, id};
use crate::vanilla::loot::json::{self, Fields};
use crate::vanilla::loot::number::{Float, Int};

pub(crate) struct Parser<'a> {
    pub(crate) predicates: Predicates<'a>,
    /// Every table's position, for references.
    pub(crate) tables: &'a BTreeMap<Id, usize>,
    /// Whether the table that is read is of a pack, which counts against the budget.
    pub(crate) charged: bool,
}

impl Parser<'_> {
    pub(crate) fn table(&self, table_id: &Id, value: &Value) -> Result<LootTable, LootError> {
        let at: &str = table_id;
        let mut fields = Fields::new(value, at)?;
        // The context type names the parameters a table may use; a missing one
        // only makes conditions false, so it is not needed here.
        fields.take("type");
        let sequence = fields.take("random_sequence");
        let sequence = sequence.map(|s| json::string(s, at).map(id)).transpose()?;
        let functions = self.predicates.functions(fields.take("modifier"), at)?;
        let pools = fields.take("pools").map(|p| json::array(p, at));
        let pools = pools.transpose()?.unwrap_or_default();
        let pools = pools.iter().map(|p| self.pool(p, at));
        let table = LootTable {
            id: Id::clone(table_id),
            random_sequence: sequence,
            functions,
            pools: pools.collect::<Result<_, _>>()?,
        };
        fields.finish()?;
        Ok(table)
    }

    fn pool(&self, value: &Value, at: &str) -> Result<Pool, LootError> {
        let mut fields = Fields::new(value, at)?;
        let rolls = Int::parse(fields.req("rolls")?, at)?;
        let bonus = fields.take("bonus_rolls").map(|b| Float::parse(b, at));
        let entries = json::array(fields.req("entries")?, at)?;
        let pool = Pool {
            condition: self.condition(&mut fields)?,
            functions: self.predicates.functions(fields.take("modifier"), at)?,
            rolls,
            bonus_rolls: bonus.transpose()?.unwrap_or(Float::Constant(0.0)),
            entries: entries
                .iter()
                .map(|e| self.entry(e, at, (&[], 0)))
                .collect::<Result<_, _>>()?,
        };
        fields.finish()?;
        Ok(pool)
    }

    fn condition(&self, fields: &mut Fields<'_>) -> Result<Option<Condition>, LootError> {
        let at = fields.at;
        let condition = fields.take("condition");
        condition
            .map(|c| self.predicates.condition(c, at))
            .transpose()
    }

    /// `outer` is the functions of the composites around the entry, which are copied into
    /// it, and the bytes that they take.
    fn entry(
        &self,
        value: &Value,
        at: &str,
        outer: (&[Function], usize),
    ) -> Result<Entry, LootError> {
        let mut fields = Fields::new(value, at)?;
        let kind = fields.id("type")?;
        let condition = self.condition(&mut fields)?;
        let budget = &self.predicates.opening.budget;
        let modifier = fields.take("modifier");
        let before = budget.left();
        let mut functions = self.predicates.functions(modifier, at)?;
        functions.extend_from_slice(outer.0);
        if self.charged {
            budget.charge(outer.1, at)?;
        }
        let composite = match &*kind {
            "minecraft:alternatives" => Some(Composite::Alternatives),
            "minecraft:group" => Some(Composite::Group),
            "minecraft:sequence" => Some(Composite::Sequence),
            _ => None,
        };
        let node = if let Some(composite) = composite {
            let children = json::array(fields.req("children")?, at)?;
            // What the names of the modifier copied, and the JSON itself.
            let own = modifier.filter(|_| self.charged);
            let own = own.map_or(0, |m| m.to_string().len());
            let size = outer.1 + own + (before - budget.left());
            let children = children
                .iter()
                .map(|c| self.entry(c, at, (&functions, size)));
            Node::Composite(composite, children.collect::<Result<_, _>>()?)
        } else {
            Node::Leaf(Leaf {
                weight: fields.int("weight", 1)?,
                quality: fields.int("quality", 0)?,
                kind: self.kind(&kind, &mut fields)?,
                functions,
            })
        };
        fields.finish()?;
        Ok(Entry { condition, node })
    }

    fn kind(&self, kind: &str, fields: &mut Fields<'_>) -> Result<Kind, LootError> {
        let at = fields.at;
        Ok(match kind {
            "minecraft:item" => Kind::Item(self.item(fields.id("name")?, at)?),
            "minecraft:empty" => Kind::Empty,
            "minecraft:dynamic" => Kind::Dynamic(fields.id("name")?),
            "minecraft:tag" => {
                let tags = &self.predicates.data.tags;
                let items = tags.members(Registry::Item, fields.req("items")?, at)?;
                let items = items.into_iter().map(|i| self.item(i, at));
                let items = items.collect::<Result<_, _>>()?;
                Kind::Tag(items, fields.flag("expand", false)?)
            }
            "minecraft:loot_table" => {
                let value = fields.req("value")?;
                if let Some(name) = value.as_str() {
                    let found = self.tables.get(&*id(name)).copied();
                    Kind::Table(
                        found.ok_or_else(|| {
                            LootError::invalid(at, format!("unknown table `{name}`"))
                        })?,
                    )
                } else {
                    Kind::Inline(Box::new(self.table(&id(at), value)?))
                }
            }
            other => return Err(LootError::unsupported(at, "entry", other)),
        })
    }

    fn item(&self, item: Id, at: &str) -> Result<Id, LootError> {
        if self.predicates.data.items.contains(&item) {
            Ok(item)
        } else {
            Err(LootError::invalid(at, format!("unknown item `{item}`")))
        }
    }
}
