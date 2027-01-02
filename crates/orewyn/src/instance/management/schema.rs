//! The API schema that `rpc.discover` returns, in the shape of vanilla's
//! `json-rpc-api-schema.json`. It is made from the table of
//! [`super::methods`], so it lists exactly what this build serves.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::method::Method;
use super::notifications::NOTIFICATIONS;

/// The type of a value on the wire.
#[derive(Debug, Clone, Copy)]
pub(super) enum Schema {
    Bool,
    Int,
    String,
    /// The type of a game rule, one of two names.
    RuleType,
    Difficulty,
    GameMode,
    /// Whether a plugin runs.
    PluginState,
    /// The weather of a world.
    Weather,
    /// The value of a game rule.
    RuleValue,
    /// The lowest level of the lines of a log.
    LogLevel,
    /// An object whose names are not fixed.
    Object,
    Array(&'static Self),
    Component(&'static Component),
}

/// A named object type.
#[derive(Debug)]
pub(super) struct Component {
    pub(super) name: &'static str,
    pub(super) properties: &'static [(&'static str, Schema)],
}

macro_rules! component {
    ($name:ident, $title:literal, { $($field:literal: $schema:expr),+ $(,)? }) => {
        pub(super) const $name: Schema = Schema::Component(&Component {
            name: $title,
            properties: &[$(($field, $schema)),+],
        });
    };
}

component!(PLUGIN, "orewyn:plugin", {
    "id": Schema::String, "version": Schema::String, "state": Schema::PluginState,
    "reason": Schema::String, "permissions": Schema::Array(&Schema::String),
});
component!(PLUGIN_CHANGE, "orewyn:plugin_change", {
    "plugins": Schema::Array(&PLUGIN), "refused": Schema::String,
});
component!(LOG_FILTER, "orewyn:log_filter", {
    "level": Schema::LogLevel, "plugin": Schema::String,
});
component!(LOG_LINE, "orewyn:log_line", {
    "time": Schema::String, "level": Schema::LogLevel, "target": Schema::String,
    "message": Schema::String, "attributes": Schema::Object,
});
component!(WORLD_TIME, "orewyn:world_time", { "game": Schema::Int, "day": Schema::Int });
component!(WORLD, "orewyn:world", {
    "id": Schema::String, "dimension": Schema::String, "players": Schema::Int,
    "loadedChunks": Schema::Int, "time": WORLD_TIME, "weather": Schema::Weather,
    "difficulty": Schema::Difficulty,
});
component!(BACKUP_END, "orewyn:backup_end", {
    "name": Schema::String, "failed": Schema::String,
});
component!(BACKUPS, "orewyn:backups", {
    "available": Schema::Bool, "running": Schema::Bool, "last": BACKUP_END,
    "names": Schema::Array(&Schema::String),
});
component!(PROFILE_ROW, "orewyn:profile_row", {
    "id": Schema::String, "totalMicros": Schema::Int, "longestMicros": Schema::Int,
    "calls": Schema::Int, "memoryBytes": Schema::Int, "traps": Schema::Int,
});
component!(PROFILE, "orewyn:profile", {
    "ticks": Schema::Int, "plugins": Schema::Array(&PROFILE_ROW),
});
component!(PREGENERATION_RUN, "orewyn:pregeneration_run", {
    "world": Schema::String, "done": Schema::Int, "total": Schema::Int,
    "missing": Schema::Int, "paused": Schema::Bool,
});
component!(PREGENERATION_END, "orewyn:pregeneration_end", {
    "run": PREGENERATION_RUN, "cancelled": Schema::Bool,
});
component!(PREGENERATION_START, "orewyn:pregeneration_start", {
    "world": Schema::String, "radius": Schema::Int, "x": Schema::Int, "z": Schema::Int,
    "border": Schema::Bool,
});
component!(PLAYER, "player", { "id": Schema::String, "name": Schema::String });
component!(VERSION, "version", { "name": Schema::String, "protocol": Schema::Int });
component!(SERVER_STATE, "server_state", {
    "players": Schema::Array(&PLAYER), "started": Schema::Bool, "version": VERSION,
});
component!(MESSAGE, "message", {
    "literal": Schema::String, "translatable": Schema::String,
    "translatableParams": Schema::Array(&Schema::String),
});
component!(SYSTEM_MESSAGE, "system_message", {
    "message": MESSAGE, "overlay": Schema::Bool, "receivingPlayers": Schema::Array(&PLAYER),
});
component!(KICK_PLAYER, "kick_player", { "message": MESSAGE, "player": PLAYER });
component!(OPERATOR, "operator", {
    "bypassesPlayerLimit": Schema::Bool, "permissionLevel": Schema::Int, "player": PLAYER,
});
component!(USER_BAN, "user_ban", {
    "expires": Schema::String, "player": PLAYER, "reason": Schema::String,
    "source": Schema::String,
});
component!(IP_BAN, "ip_ban", {
    "expires": Schema::String, "ip": Schema::String, "reason": Schema::String,
    "source": Schema::String,
});
component!(INCOMING_IP_BAN, "incoming_ip_ban", {
    "expires": Schema::String, "ip": Schema::String, "player": PLAYER,
    "reason": Schema::String, "source": Schema::String,
});

component!(TYPED_RULE, "typed_game_rule", {
    "key": Schema::String, "type": Schema::RuleType, "value": Schema::RuleValue,
});
component!(UNTYPED_RULE, "untyped_game_rule", {
    "key": Schema::String, "value": Schema::RuleValue,
});

component!(WORLD_RULE, "orewyn:world_game_rule", {
    "world": Schema::String, "key": Schema::String, "value": Schema::RuleValue,
});
component!(WORLD_RULE_CHANGE, "orewyn:world_game_rule_change", {
    "worlds": Schema::Array(&Schema::String), "gamerule": TYPED_RULE,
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
            Schema::Difficulty => {
                let names = crate::model::Difficulty::ALL.map(crate::model::Difficulty::name);
                self.named_type("difficulty", &names)
            }
            Schema::GameMode => self.named_type(
                "game_type",
                &["survival", "creative", "adventure", "spectator"],
            ),
            Schema::PluginState => self.named_type("orewyn:plugin_state", &["on", "off", "paused"]),
            Schema::Weather => self.named_type("orewyn:weather", &["clear", "rain", "thunder"]),
            Schema::RuleType => json!({ "type": "string", "enum": ["integer", "boolean"] }),
            Schema::RuleValue => json!({ "type": ["boolean", "integer"] }),
            Schema::LogLevel => self.named_type(
                "orewyn:log_level",
                &["error", "warn", "info", "debug", "trace"],
            ),
            Schema::Object => json!({ "type": "object" }),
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

    /// A string type with a name of its own and these values.
    fn named_type(&mut self, name: &'static str, values: &[&str]) -> Value {
        let object = json!({ "type": "string", "enum": values });
        self.0.entry(name).or_insert(object);
        json!({ "$ref": format!("#/components/schemas/{name}") })
    }

    fn named(&mut self, name: &str, schema: Schema) -> Value {
        json!({ "name": name, "schema": self.refer(schema) })
    }

    /// A parameter, which is never optional.
    fn required(&mut self, name: &str, schema: Schema) -> Value {
        json!({ "name": name, "required": true, "schema": self.refer(schema) })
    }
}

/// The whole document for `methods`.
pub(super) fn discover<'a>(methods: impl Iterator<Item = &'a Method>) -> Value {
    let mut components = Components::default();
    let mut listed: Vec<Value> = methods
        .map(|m| {
            let params: Vec<Value> = m
                .param
                .iter()
                .map(|(name, schema)| components.required(name, *schema))
                .collect();
            json!({
                "name": m.name,
                "description": m.description,
                "params": params,
                "result": components.named(m.result.0, m.result.1),
            })
        })
        .collect();
    listed.extend(NOTIFICATIONS.iter().map(|n| {
        json!({
            "name": n.name,
            "description": n.description,
            "params": n
                .param
                .iter()
                .map(|(name, schema)| components.required(name, *schema))
                .collect::<Vec<_>>(),
        })
    }));
    json!({
        "openrpc": "1.3.2",
        "info": { "title": "Minecraft Server JSON-RPC", "version": "3.1.0" },
        "methods": listed,
        "components": { "schemas": components.0 },
    })
}
