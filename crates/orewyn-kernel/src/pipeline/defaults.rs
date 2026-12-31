//! What each field is before any decision.

use crate::model::{EffectChange, Text};

use crate::kernel::effects::field_duration;
use crate::kernel::events::resolve::Defaults;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{
    ActCall, Body, BuildAct, BuildCall, Datum, LifeCall, PlayerAct, drop_element,
};
use crate::kernel::tick::State;

/// The defaults of an event: the edge's server list entry for a ping, an
/// empty text for each tab list field.
fn of(core: &Core) -> Defaults {
    let mut d = Defaults::default();
    match &core.body {
        Body::Ping(r) => {
            let v = &r.defaults;
            for (field, value) in [
                ("motd", Datum::Text(v.motd.clone())),
                ("version-name", Datum::Str(v.version_name.clone())),
                ("protocol", Datum::Int(i64::from(v.protocol))),
                ("online", Datum::Int(i64::from(v.online))),
                ("max", Datum::Int(i64::from(v.max))),
            ] {
                d.one.insert(field.to_owned(), value);
            }
            if let Some(png) = &v.favicon {
                d.one
                    .insert("favicon".to_owned(), Datum::Bytes(png.clone()));
            }
            d.many.insert(
                "sample".to_owned(),
                v.sample.iter().cloned().map(Datum::Entry).collect(),
            );
        }
        Body::Portal(p) => {
            d.one.insert("to".to_owned(), Datum::Str(p.to.clone()));
        }
        Body::Life(call) => of_life(call, &mut d),
        Body::Act(ActCall { act, .. }) => of_act(act, &mut d),
        Body::Damage(c) => {
            for (field, value) in [
                ("damage", c.damage),
                ("armor", c.armor),
                ("toughness", c.toughness),
                ("armor-effectiveness", c.armor_effectiveness),
                ("resistance", c.resistance),
                ("protection", c.protection),
                ("absorption", c.absorption),
            ] {
                d.one.insert(field.to_owned(), Datum::Int(value));
            }
        }
        Body::Build(BuildCall {
            act: BuildAct::Break {
                drops, experience, ..
            },
            ..
        }) => of_drops(drops, *experience, &mut d),
        Body::MobDeath(c) => of_drops(&c.drops, c.experience, &mut d),
        Body::Effect(c) => {
            let effect = match &c.change {
                EffectChange::Give(new) => Some(new),
                EffectChange::Take(_) => c.had.as_ref(),
            };
            if let Some(e) = effect {
                let amplifier = Datum::Int(i64::from(e.amplifier));
                d.one.insert("amplifier".to_owned(), amplifier);
                let duration = Datum::Int(field_duration(e.duration));
                d.one.insert("duration".to_owned(), duration);
            }
        }
        Body::Join(_) => {
            for f in ["tab-header", "tab-footer"] {
                d.one.insert(f.to_owned(), Datum::Text(Text::default()));
            }
        }
        _ => {}
    }
    d
}

/// What a broken block or a dead mob leaves.
fn of_drops(drops: &[(String, u32)], experience: u32, d: &mut Defaults) {
    let elements = drops
        .iter()
        .map(|(item, count)| Datum::Str(drop_element(item, *count)));
    d.many.insert("drops".to_owned(), elements.collect());
    let points = Datum::Int(i64::from(experience));
    d.one.insert("experience".to_owned(), points);
}

/// What the client sent or vanilla would do.
fn of_act(act: &PlayerAct, d: &mut Defaults) {
    let mut one = |field: &str, value| {
        d.one.insert(field.to_owned(), value);
    };
    match act {
        PlayerAct::EditSign { lines, .. } => one("lines", Datum::Strings(lines.clone())),
        PlayerAct::RenameItem { name, .. } => one("name", Datum::Str(name.clone())),
        PlayerAct::EditBook { pages, title, .. } => {
            one("pages", Datum::Strings(pages.clone()));
            if let Some(title) = title {
                one("title", Datum::Str(title.clone()));
            }
        }
        PlayerAct::Enchant { cost, .. } => one("cost", Datum::Int(i64::from(*cost))),
        PlayerAct::Experience { amount, .. } => one("amount", Datum::Int(*amount)),
        PlayerAct::StepOn { .. }
        | PlayerAct::TakeLecternBook { .. }
        | PlayerAct::CreativeText { .. } => {}
    }
}

/// The game rule at a death, the expected world at a respawn.
fn of_life(call: &LifeCall, d: &mut Defaults) {
    let (field, value) = match call {
        LifeCall::Death { keep_inventory, .. } => {
            ("keep-inventory", Datum::Int(i64::from(*keep_inventory)))
        }
        LifeCall::Respawn { to, .. } => ("to", Datum::Str(to.clone())),
    };
    d.one.insert(field.to_owned(), value);
}

impl State {
    /// The defaults of an event. Those of a chat message need the players.
    pub(crate) fn event_defaults(&self, core: &Core) -> Defaults {
        match &core.body {
            Body::Client(e) => self.chat_defaults(e),
            _ => of(core),
        }
    }
}
