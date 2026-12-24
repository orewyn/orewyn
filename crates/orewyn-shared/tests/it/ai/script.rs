//! What the scripted goals, sensors and behaviours of one case read and write.

use serde_json::Value;

/// The context of a case: the names that a step switches on, and what happened in it.
#[derive(Debug, Default)]
pub struct Script {
    step: Value,
    pub log: Vec<String>,
}

impl Script {
    pub fn next(&mut self, step: &Value) {
        self.step = step.clone();
        self.log.clear();
    }

    /// Whether the list `key` of the step holds `name`.
    pub fn has(&self, key: &str, name: &str) -> bool {
        super::list(&self.step[key]).any(|v| v.as_str() == Some(name))
    }

    pub fn note(&mut self, what: &str, name: &str) {
        self.log.push(format!("{what} {name}"));
    }
}
