//! Reading a sidecar file and checking the rules of its format.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::def::{DecisionKind, EventDef, FieldDef, FieldType, MergeRule, Timeout};
use crate::plugin::manifest::Role;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawField {
    #[serde(rename = "type")]
    ty: FieldType,
    #[serde(default)]
    min: Option<i64>,
    #[serde(default)]
    max: Option<i64>,
    merge: Option<MergeRule>,
    kinds: Option<Vec<DecisionKind>>,
    timeout: Option<Timeout>,
    #[serde(default)]
    check: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawEvent {
    #[serde(default)]
    world: bool,
    /// Empty: the file's `roles`, or both.
    #[serde(default)]
    roles: Vec<Role>,
    #[serde(default)]
    stages: Vec<String>,
    #[serde(default)]
    field: BTreeMap<String, RawField>,
}

fn both_roles() -> Vec<Role> {
    vec![Role::Proxy, Role::Game]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawContract {
    #[serde(default, rename = "read-only")]
    read_only: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
    /// The roles of each event that names none.
    #[serde(default)]
    roles: Vec<Role>,
    #[serde(default)]
    event: BTreeMap<String, RawEvent>,
    #[serde(default)]
    contract: BTreeMap<String, RawContract>,
}

/// A parsed sidecar file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sidecar {
    /// The events it defines.
    pub events: Vec<EventDef>,
    /// The contract functions marked read-only, as `(contract, function)`.
    pub read_only: Vec<(String, String)>,
}

/// Parses a sidecar file and checks every rule of the format: each field
/// has a merge rule, kinds that the rule accepts and a timeout result.
///
/// # Errors
///
/// The first problem, with the event and the field.
pub fn parse_sidecar(text: &str) -> Result<Sidecar, String> {
    let raw: RawFile = toml::from_str(text).map_err(|e| e.to_string())?;
    let mut out = Sidecar::default();
    for (id, mut ev) in raw.event {
        if ev.roles.is_empty() {
            ev.roles.clone_from(&raw.roles);
        }
        out.events.push(build_event(&id, ev)?);
    }
    for (contract, c) in raw.contract {
        for f in c.read_only {
            out.read_only.push((contract.clone(), f));
        }
    }
    Ok(out)
}

/// Builds and checks one event from its raw table.
pub(crate) fn build_event(id: &str, ev: RawEvent) -> Result<EventDef, String> {
    let mut fields = Vec::new();
    for (name, f) in ev.field {
        fields.push(build_field(id, &name, f)?);
    }
    for stage in &ev.stages {
        let ok = fields
            .iter()
            .any(|f| &f.name == stage && f.rule == MergeRule::Value && f.ty == FieldType::Int);
        if !ok {
            return Err(format!(
                "{id}: stage `{stage}` is not a numeric field with the value rule"
            ));
        }
    }
    Ok(EventDef {
        id: id.to_owned(),
        roles: if ev.roles.is_empty() {
            both_roles()
        } else {
            ev.roles
        },
        world: ev.world,
        fields,
        stages: ev.stages,
    })
}

fn build_field(event: &str, name: &str, f: RawField) -> Result<FieldDef, String> {
    let at = format!("{event} field `{name}`");
    let rule = f
        .merge
        .ok_or_else(|| format!("{at}: no merge rule (`merge = ...`)"))?;
    let timeout = f
        .timeout
        .ok_or_else(|| format!("{at}: no timeout result (`timeout = \"open\"` or `\"closed\"`)"))?;
    let kinds = f
        .kinds
        .filter(|k| !k.is_empty())
        .ok_or_else(|| format!("{at}: no decision kinds (`kinds = [...]`)"))?;
    let want = match rule {
        MergeRule::Veto => &[FieldType::Flag][..],
        MergeRule::Value => &[
            FieldType::Text,
            FieldType::String,
            FieldType::Int,
            FieldType::Bytes,
            FieldType::Player,
            FieldType::Strings,
        ],
        MergeRule::SetOps => &[FieldType::Entries, FieldType::Player, FieldType::String],
        MergeRule::Pipeline => &[FieldType::Text],
    };
    if !want.contains(&f.ty) {
        return Err(format!(
            "{at}: the {} rule does not fit type {:?}",
            rule.as_str(),
            f.ty
        ));
    }
    for k in &kinds {
        if !rule.accepts().contains(k) {
            return Err(format!(
                "{at}: the {} rule does not accept `{}`",
                rule.as_str(),
                k.as_str()
            ));
        }
        if *k == DecisionKind::Modify && f.ty != FieldType::Int {
            return Err(format!("{at}: modify needs a numeric field"));
        }
    }
    let (min, max) = (f.min.unwrap_or(i64::MIN), f.max.unwrap_or(i64::MAX));
    if min > max {
        return Err(format!("{at}: min {min} is over max {max}"));
    }
    Ok(FieldDef {
        name: name.to_owned(),
        ty: f.ty,
        min,
        max,
        rule,
        kinds,
        timeout,
        check: f.check,
    })
}
