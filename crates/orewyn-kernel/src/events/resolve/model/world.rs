//! The event of the model, what its six plugins decide, and the rules of the merge.

use orewyn_contracts::{
    Band, DecisionKind, EventDef, FieldDef, FieldType, MergeRule, PluginId, Timeout,
};

use super::super::{Decided, Defaults, Resolution};
use crate::kernel::events::decision::{Origin, Outcome};
use crate::kernel::events::wire::{Datum, Decision, Modifier, Op};

/// The plugins of the model.
pub(super) const PLUGINS: usize = 6;
/// The apply check of the field `amount`.
pub(super) const CHECK: &str = "amount-fits";

fn field(name: &str, ty: FieldType, rule: MergeRule, check: Option<&str>) -> FieldDef {
    FieldDef {
        name: name.to_owned(),
        ty,
        min: 0,
        max: 100,
        rule,
        kinds: rule.accepts().to_vec(),
        timeout: Timeout::Open,
        check: check.map(str::to_owned),
    }
}

pub(super) fn event() -> EventDef {
    EventDef {
        id: "test:model/event".to_owned(),
        roles: Vec::new(),
        world: false,
        fields: vec![
            field("cancel", FieldType::Flag, MergeRule::Veto, None),
            field("amount", FieldType::Int, MergeRule::Value, Some(CHECK)),
            field("tags", FieldType::Strings, MergeRule::SetOps, None),
        ],
        stages: Vec::new(),
    }
}

pub(super) fn defaults() -> Defaults {
    let mut defaults = Defaults::default();
    defaults.one.insert("amount".to_owned(), Datum::Int(1));
    defaults.many.insert("tags".to_owned(), vec![tag("a")]);
    defaults
}

fn tag(name: &str) -> Datum {
    Datum::Str(name.to_owned())
}

/// The band of each plugin and what it decides.
fn plugin(n: usize) -> (Band, Vec<(&'static str, Op)>) {
    let set = |v| ("amount", Op::Set(Datum::Int(v)));
    let add = |v| ("amount", Op::Modify(Modifier::Plus(v)));
    match n {
        0 => (Band::Admin, vec![("cancel", Op::Allow), set(5)]),
        1 => (Band::Admin, vec![("cancel", Op::Cancel), add(2.0)]),
        2 => (
            Band::Protection,
            vec![("cancel", Op::Cancel), ("tags", Op::Remove(tag("a")))],
        ),
        3 => (
            Band::Gameplay,
            vec![
                ("amount", Op::Override(Datum::Int(9))),
                ("tags", Op::Add(tag("b"))),
            ],
        ),
        4 => (Band::Gameplay, vec![set(7), ("tags", Op::Add(tag("a")))]),
        _ => (
            Band::Cosmetic,
            vec![("tags", Op::Remove(tag("b"))), add(3.0)],
        ),
    }
}

/// The decisions of the plugins that answered, in the order of their answers.
pub(super) fn decided(order: &[usize]) -> Vec<Decided> {
    let of = |&n: &usize| {
        let (band, decisions) = plugin(n);
        // A constant ID, which parses.
        let id: Option<PluginId> = format!("test:p{n}").parse().ok();
        decisions.into_iter().filter_map(move |(field, op)| {
            Some(Decided {
                origin: Origin {
                    band,
                    rank: 0,
                    plugin: id.clone()?,
                },
                decision: Decision {
                    field: field.to_owned(),
                    op,
                },
            })
        })
    };
    order.iter().flat_map(of).collect()
}

/// Whether `resolution` is what the rules give for the plugins in `order`, worked out apart
/// from the merge.
pub(super) fn rules_hold(order: &[usize], resolution: &Resolution) -> bool {
    let has = |n: usize| order.contains(&n);
    // The admin Cancel stands; an admin Allow lifts the Cancel of a lower band.
    let cancelled = has(1) || (has(2) && !has(0));
    let kind = |kind: DecisionKind| resolution.records.iter().filter(move |r| r.kind == kind);
    let overridden = kind(DecisionKind::Override).any(|r| matches!(r.outcome, Outcome::Dropped(_)));
    let amount = resolution.fields.iter().find(|f| f.field == "amount");
    let override_wins =
        !has(3) || overridden || amount.is_some_and(|f| f.values == [Datum::Int(9)]);
    let tags = resolution.fields.iter().find(|f| f.field == "tags");
    let removed_stay_out = tags.is_none_or(|f| {
        !(has(2) && f.values.contains(&tag("a")) || has(5) && f.values.contains(&tag("b")))
    });
    resolution.cancelled == cancelled && override_wins && removed_stay_out
}
