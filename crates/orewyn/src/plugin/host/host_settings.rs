//! The host contract `host:settings/read`: the values and files of a plugin's folder.

use crate::plugin::contracts::{ContractError, Value};
use crate::kernel::Worlds;

use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    plugin: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    match (function, args) {
        ("get", [Value::Str(key)]) => worlds
            .plugin_values(plugin)
            .remove(key)
            .map(Value::Str)
            .ok_or_else(|| failed(format!("no setting `{key}`"))),
        ("keys", []) => Ok(Value::Str(
            worlds
                .plugin_values(plugin)
                .into_keys()
                .collect::<Vec<_>>()
                .join("\n"),
        )),
        ("files", []) => Ok(Value::Str(worlds.plugin_file_names(plugin).join("\n"))),
        ("file", [Value::Str(path)]) => worlds
            .plugin_file(plugin, path)
            .map(Value::Bytes)
            .ok_or_else(|| failed(format!("no file `{path}`"))),
        (f, _) => Err(bad(f)),
    }
}
