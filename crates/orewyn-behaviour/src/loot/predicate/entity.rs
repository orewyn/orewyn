//! `EntityPredicate` and `DamageSourcePredicate`.

use serde_json::Value;

use super::ItemPredicate;
use crate::vanilla::loot::context::{Entity, LootContext};
use crate::vanilla::loot::data::{LootData, Registry};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::json::{self, Fields};

#[derive(Clone, Debug, Default)]
pub(crate) struct EntityPredicate {
    types: Option<Vec<Id>>,
    on_fire: Option<bool>,
    baby: Option<bool>,
    vehicle: Option<Box<EntityPredicate>>,
    mainhand: Option<ItemPredicate>,
    components: Vec<(Id, String)>,
    sheared: Option<bool>,
    size: Option<(i32, i32)>,
    in_open_water: Option<bool>,
    captain: Option<bool>,
}

impl EntityPredicate {
    pub(crate) fn parse(value: &Value, data: &LootData, at: &str) -> Result<Self, LootError> {
        let mut fields = Fields::new(value, at)?;
        let mut out = Self::default();
        if let Some(types) = fields.take("minecraft:entity_type") {
            out.types = Some(data.tags.members(Registry::EntityType, types, at)?);
        }
        if let Some(flags) = fields.take("minecraft:flags") {
            let mut flags = Fields::new(flags, at)?;
            out.on_fire = optional_flag(&mut flags, "is_on_fire")?;
            out.baby = optional_flag(&mut flags, "is_baby")?;
            flags.finish()?;
        }
        if let Some(vehicle) = fields.take("minecraft:vehicle") {
            out.vehicle = Some(Box::new(Self::parse(vehicle, data, at)?));
        }
        if let Some(equipment) = fields.take("minecraft:equipment") {
            let mut equipment = Fields::new(equipment, at)?;
            let mainhand = equipment.req("mainhand")?;
            out.mainhand = Some(ItemPredicate::parse(mainhand, data, at)?);
            equipment.finish()?;
        }
        if let Some(components) = fields.take("minecraft:components") {
            let components = components.as_object();
            for (key, value) in components.into_iter().flatten() {
                let value = json::string(value, at)?.to_owned();
                out.components.push((Id::from(key.as_str()), value));
            }
        }
        out.type_specific(&mut fields)?;
        fields.finish()?;
        Ok(out)
    }

    fn type_specific(&mut self, fields: &mut Fields<'_>) -> Result<(), LootError> {
        let at = fields.at;
        let mut one = |key: &str, inner: &str| -> Result<Option<&Value>, LootError> {
            let Some(value) = fields.take(key) else {
                return Ok(None);
            };
            let mut value = Fields::new(value, at)?;
            let found = value.req(inner)?;
            value.finish()?;
            Ok(Some(found))
        };
        let flag = |v: Option<&Value>| v.map(|v| v.as_bool().unwrap_or_default());
        self.sheared = flag(one("minecraft:type_specific/sheep", "sheared")?);
        self.in_open_water = flag(one(
            "minecraft:type_specific/fishing_hook",
            "in_open_water",
        )?);
        self.captain = flag(one("minecraft:type_specific/raider", "is_captain")?);
        if let Some(size) = one("minecraft:type_specific/cube_mob", "size")? {
            self.size = Some(if size.is_object() {
                let mut range = Fields::new(size, at)?;
                let out = (range.int("min", i32::MIN)?, range.int("max", i32::MAX)?);
                range.finish()?;
                out
            } else {
                let exact = json::int(size, at)?;
                (exact, exact)
            });
        }
        Ok(())
    }

    pub(crate) fn test(&self, entity: &Entity<'_>) -> bool {
        let is = |want: Option<bool>, got: Option<bool>| want.is_none_or(|w| got == Some(w));
        let types = self.types.as_ref();
        types.is_none_or(|t| t.iter().any(|t| **t == *entity.entity_type))
            && is(self.on_fire, Some(entity.on_fire))
            && is(self.baby, Some(entity.baby))
            && is(self.sheared, entity.sheared)
            && is(self.in_open_water, entity.in_open_water)
            && is(self.captain, entity.captain)
            && self
                .size
                .is_none_or(|(min, max)| entity.size.is_some_and(|s| s >= min && s <= max))
            && self
                .vehicle
                .as_ref()
                .is_none_or(|p| entity.vehicle.is_some_and(|v| p.test(v)))
            && self.mainhand.as_ref().is_none_or(|p| {
                let held = entity.equipment.iter().find(|(s, _)| *s == "mainhand");
                held.is_some_and(|(_, stack)| p.test(stack))
            })
            && self.components.iter().all(|(key, value)| {
                let mut have = entity.components.iter();
                have.any(|(k, v)| *k == &**key && v == value)
            })
    }
}

fn optional_flag(fields: &mut Fields<'_>, key: &str) -> Result<Option<bool>, LootError> {
    match fields.take(key) {
        None => Ok(None),
        Some(v) => v
            .as_bool()
            .map(Some)
            .ok_or_else(|| LootError::invalid(fields.at, format!("`{key}` is not a boolean"))),
    }
}

/// `DamageSourcePredicate`: the damage type's tags and the entities behind it.
#[derive(Clone, Debug)]
pub(crate) struct Damage {
    direct: Option<EntityPredicate>,
    source: Option<EntityPredicate>,
    /// Damage types of a tag, and whether the source must be one of them.
    tags: Vec<(Vec<Id>, bool)>,
}

impl Damage {
    pub(crate) fn parse(value: &Value, data: &LootData, at: &str) -> Result<Self, LootError> {
        let mut fields = Fields::new(value, at)?;
        let mut entity = |key: &str| {
            let value = fields.take(key);
            value
                .map(|v| EntityPredicate::parse(v, data, at))
                .transpose()
        };
        let direct = entity("direct_entity")?;
        let source = entity("source_entity")?;
        let mut tags = Vec::new();
        if let Some(list) = fields.take("tags") {
            for entry in json::array(list, at)? {
                let mut entry = Fields::new(entry, at)?;
                let tag = entry.id("id")?;
                let tag = crate::vanilla::loot::item::id(tag.trim_start_matches('#'));
                let members = data.tags.tag(Registry::DamageType, &tag, at)?;
                tags.push((members.to_vec(), entry.flag("expected", true)?));
                entry.finish()?;
            }
        }
        fields.finish()?;
        Ok(Self {
            direct,
            source,
            tags,
        })
    }

    pub(crate) fn test(&self, context: &LootContext<'_>) -> bool {
        let Some(damage) = context.damage_type else {
            return false;
        };
        let entity = |want: &Option<EntityPredicate>, got: Option<&Entity<'_>>| {
            want.as_ref().is_none_or(|p| got.is_some_and(|e| p.test(e)))
        };
        let tags = self.tags.iter();
        entity(&self.direct, context.direct_attacker)
            && entity(&self.source, context.attacker)
            && tags
                .into_iter()
                .all(|(members, expected)| members.iter().any(|m| **m == *damage) == *expected)
    }
}
