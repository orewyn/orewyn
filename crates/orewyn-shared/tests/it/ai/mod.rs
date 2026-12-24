//! The goal selector and the brain do what vanilla's do. The cases are in `tests/ai/cases.json`;
//! `cargo xtask ai-record` plays them on vanilla's own classes into `tests/ai/recording.json`.

mod brain;
mod goals;
mod random;
mod script;

use serde_json::Value;

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_default()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn names(value: &Value) -> Vec<String> {
    list(value)
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}

/// Pairs each case with its recording, and fails when the two files are out of step.
fn recorded(kind: &str) -> Vec<(Value, Value)> {
    let cases = json(include_str!("../../ai/cases.json"));
    let recording = json(include_str!("../../ai/recording.json"));
    let cases: Vec<Value> = list(&cases[kind]).cloned().collect();
    let answers: Vec<Value> = list(&recording[kind]).cloned().collect();
    assert!(!cases.is_empty() && cases.len() == answers.len());
    cases
        .into_iter()
        .zip(answers)
        .inspect(|(case, answer)| assert_eq!(case["name"], answer["name"]))
        .collect()
}
