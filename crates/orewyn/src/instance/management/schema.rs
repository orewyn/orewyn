//! The API schema that `rpc.discover` returns, in the shape of vanilla's
//! `json-rpc-api-schema.json`. It is made from the table of
//! [`super::methods`], so it lists exactly what this build serves.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::methods::Method;

/// The type of a value on the wire.
#[derive(Debug, Clone, Copy)]
pub(super) enum Schema {
    Bool,
    Int,
    String,
    Array(&'static Self),
    Component(&'static Component),
}

/// A named object type.
#[derive(Debug)]
pub(super) struct Component {
    pub(super) name: &'static str,
    pub(super) properties: &'static [(&'static str, Schema)],
}

pub(super) const PLAYER: Schema = Schema::Component(&Component {
    name: "player",
    properties: &[("id", Schema::String), ("name", Schema::String)],
});

const VERSION: Schema = Schema::Component(&Component {
    name: "version",
    properties: &[("name", Schema::String), ("protocol", Schema::Int)],
});

pub(super) const SERVER_STATE: Schema = Schema::Component(&Component {
    name: "server_state",
    properties: &[
        ("players", Schema::Array(&PLAYER)),
        ("started", Schema::Bool),
        ("version", VERSION),
    ],
});

/// The types that the methods name, each once.
#[derive(Default)]
struct Components(BTreeMap<&'static str, Value>);

impl Components {
    fn refer(&mut self, schema: Schema) -> Value {
        match schema {
            Schema::Bool => json!({ "type": "boolean" }),
            Schema::Int => json!({ "type": "integer" }),
            Schema::String => json!({ "type": "string" }),
            Schema::Array(items) => json!({ "type": "array", "items": self.refer(*items) }),
            Schema::Component(c) => {
                if !self.0.contains_key(c.name) {
                    let properties: Map<String, Value> = c
                        .properties
                        .iter()
                        .map(|(name, s)| ((*name).to_owned(), self.refer(*s)))
                        .collect();
                    let object = json!({ "type": "object", "properties": properties });
                    self.0.insert(c.name, object);
                }
                json!({ "$ref": format!("#/components/schemas/{}", c.name) })
            }
        }
    }

    fn named(&mut self, name: &str, schema: Schema) -> Value {
        json!({ "name": name, "schema": self.refer(schema) })
    }
}

/// The whole document for `methods`.
pub(super) fn discover(methods: &[Method]) -> Value {
    let mut components = Components::default();
    let methods: Vec<Value> = methods
        .iter()
        .map(|m| {
            let params: Vec<Value> = m
                .param
                .iter()
                .map(|(name, schema)| {
                    let mut param = components.named(name, *schema);
                    if let Some(param) = param.as_object_mut() {
                        param.insert("required".to_owned(), Value::Bool(true));
                    }
                    param
                })
                .collect();
            json!({
                "name": m.name,
                "description": m.description,
                "params": params,
                "result": components.named(m.result.0, m.result.1),
            })
        })
        .collect();
    json!({
        "openrpc": "1.3.2",
        "info": { "title": "Minecraft Server JSON-RPC", "version": "3.1.0" },
        "methods": methods,
        "components": { "schemas": components.0 },
    })
}
