//! `gamerule`: asks and sets the rules of the sender's world, with vanilla's messages.

use crate::model::command::Invocation;
use orewyn_shared::world::game_rules::{GameRule, RuleValue};

use super::Source;
use crate::kernel::tick::State;

pub(crate) fn shown(value: RuleValue) -> String {
    match value {
        RuleValue::Bool(b) => b.to_string(),
        RuleValue::Int(i) => i.to_string(),
    }
}

pub(super) fn gamerule(st: &mut State, by: &Source, i: &Invocation) {
    let world = by.world.clone();
    let Some(rule) = GameRule::from_id(i.arg("rule")) else {
        return st.reply(by, &format!("Unknown game rule: {}", i.arg("rule")));
    };
    let text = i.arg("value");
    if text.is_empty() {
        let value = st.rules_of(&world).value(rule);
        st.result(match value {
            RuleValue::Bool(b) => i32::from(b),
            RuleValue::Int(i) => i,
        });
        let now = shown(value);
        let message = format!("Gamerule {} is currently set to: {now}", rule.id());
        return st.answer(by, &message);
    }
    let set = RuleValue::parse(rule, text).and_then(|v| {
        st.set_rule(&world, rule, v)
            .map(|()| v)
            .map_err(|e| e.to_string())
    });
    match set {
        Ok(v) => {
            let message = format!("Gamerule {} is now set to: {}", rule.id(), shown(v));
            st.success(by, &message);
        }
        Err(why) => st.reply(by, &why),
    }
}
