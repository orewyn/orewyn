//! One advancement file.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{Display, Rewards, display};
use crate::vanilla::progress::predicate::{Compiler, Pred, field};
use crate::vanilla::progress::trigger::{Field, Kind};
use crate::vanilla::progress::{Error, Id, Trigger};

/// More criteria than any advancement needs; vanilla's largest has about 70.
const MAX_CRITERIA: usize = 1024;

/// The `player` condition that every trigger takes.
const PLAYER: Field = Field::new("player", &["player"], Kind::Condition);

pub(crate) struct Parsed {
    pub parent: Option<Id>,
    /// Criteria in name order.
    pub criteria: Vec<(Box<str>, Trigger, Pred)>,
    /// Groups of positions in `criteria`.
    pub requirements: Vec<Vec<u32>>,
    pub rewards: Rewards,
    pub display: Option<Display>,
}

pub(crate) fn advancement(c: &mut Compiler<'_>, v: &Value) -> Result<Parsed, Error> {
    let map = c.object(v)?;
    let parent = map.get("parent").and_then(Value::as_str);
    let raw = map.get("criteria").ok_or_else(|| c.error("no criteria"))?;
    let raw = c.object(raw)?;
    if raw.is_empty() || raw.len() > MAX_CRITERIA {
        return Err(c.error(format!("{} criteria", raw.len())));
    }
    let sorted: BTreeMap<&String, &Value> = raw.iter().collect();
    let mut criteria = Vec::with_capacity(sorted.len());
    for (name, value) in sorted {
        let (trigger, pred) = criterion(c, value)?;
        criteria.push((name.as_str().into(), trigger, pred));
    }
    let requirements = requirements(c, map.get("requirements"), &criteria)?;
    Ok(Parsed {
        parent: parent.map(Id::parse).transpose()?,
        requirements,
        rewards: match map.get("rewards") {
            Some(r) => display::rewards(c, r)?,
            None => Rewards::default(),
        },
        display: map
            .get("display")
            .map(|d| display::display(c, d))
            .transpose()?,
        criteria,
    })
}

fn criterion(c: &mut Compiler<'_>, v: &Value) -> Result<(Trigger, Pred), Error> {
    let name = v.get("trigger").and_then(Value::as_str);
    let trigger = name
        .and_then(Trigger::by_id)
        .ok_or_else(|| c.error(format!("unknown trigger {name:?}")))?;
    let mut parts = Vec::new();
    if let Some(conditions) = v.get("conditions") {
        for (key, value) in c.object(conditions)? {
            let spec = (trigger.spec().fields.iter())
                .find(|f| f.condition == key)
                .or_else(|| (key == PLAYER.condition).then_some(&PLAYER));
            parts.push(match spec {
                Some(spec) => c.condition_field(spec, value)?,
                None => field(&[key], c.unsupported(format!("field.{key}"), value)),
            });
        }
    }
    Ok((trigger, Pred::All(parts)))
}

/// Without `requirements`, every criterion is needed.
fn requirements(
    c: &Compiler<'_>,
    v: Option<&Value>,
    criteria: &[(Box<str>, Trigger, Pred)],
) -> Result<Vec<Vec<u32>>, Error> {
    let position: BTreeMap<&str, u32> = (criteria.iter())
        .map(|(name, ..)| name.as_ref())
        .zip(0..)
        .collect();
    let Some(v) = v else {
        return Ok(position.values().map(|&i| vec![i]).collect());
    };
    let groups: Vec<Vec<String>> =
        serde_json::from_value(v.clone()).map_err(|e| c.error(format!("bad requirements: {e}")))?;
    let mut used = vec![false; criteria.len()];
    let mut out = Vec::with_capacity(groups.len());
    for group in groups {
        let mut indices = Vec::with_capacity(group.len());
        for name in group {
            let &i = position
                .get(name.as_str())
                .ok_or_else(|| c.error(format!("requirement names no criterion: {name}")))?;
            if let Some(u) = used.get_mut(i as usize) {
                *u = true;
            }
            indices.push(i);
        }
        out.push(indices);
    }
    if used.contains(&false) {
        return Err(c.error("a criterion is in no requirement"));
    }
    Ok(out)
}
