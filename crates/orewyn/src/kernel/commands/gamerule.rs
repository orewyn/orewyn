//! `gamerule`: asks and sets the rules of the sender's world, with vanilla's messages.

use crate::model::command::Invocation;
use orewyn_shared::world::game_rules::{GameRule, RuleKind, RuleValue};

use super::Source;
use crate::kernel::tick::State;

/// The value of a word for a rule, or why it is none.
fn value_of(rule: GameRule, word: &str) -> Result<RuleValue, String> {
    match rule.kind() {
        RuleKind::Bool { .. } => word
            .parse()
            .map(RuleValue::Bool)
            .map_err(|_| format!("Invalid boolean, expected 'true' or 'false' but found '{word}'")),
        RuleKind::Int { .. } => word
            .parse()
            .map(RuleValue::Int)
            .map_err(|_| format!("Invalid integer '{word}'")),
    }
}

fn shown(value: RuleValue) -> String {
    match value {
        RuleValue::Bool(b) => b.to_string(),
        RuleValue::Int(i) => i.to_string(),
    }
}

pub(super) fn gamerule(st: &mut State, by: Source, i: &Invocation) {
    let world = st.world_of_source(by);
    let Some(rule) = GameRule::from_id(i.arg("rule")) else {
        return st.reply(by, &format!("Unknown game rule: {}", i.arg("rule")));
    };
    let text = i.arg("value");
    if text.is_empty() {
        let now = shown(st.rules_of(&world).value(rule));
        let message = format!("Gamerule {} is currently set to: {now}", rule.id());
        return st.answer(by, &message);
    }
    let set = value_of(rule, text).and_then(|v| {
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
