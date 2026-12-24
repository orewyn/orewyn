//! The host contracts `host:settings/read` and `write`: the values and files of
//! a plugin's folder.

use orewyn_shared::world::db::encode;

use crate::kernel::{FolderWrite, Worlds};
use crate::model::FolderChange;
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::valid_file_path;

use crate::plugin::host::folders::{CONFIG, MAX_BYTES, MAX_FILES};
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
            .ok_or_else(|| no_file(path)),
        ("tree", [Value::Str(path)]) => {
            let text = text(worlds, plugin, path)?.ok_or_else(|| no_file(path))?;
            crate::config::plugin_tree(&text)
                .map(|tree| Value::Bytes(encode(&tree)))
                .map_err(|e| failed(format!("{path}: {e}")))
        }
        (f, _) => Err(bad(f)),
    }
}

/// Answers one call of `host:settings/write`.
pub(crate) fn write(
    worlds: &Worlds,
    plugin: &str,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let (
        "add",
        [
            Value::Str(path),
            Value::Str(key),
            Value::Str(value),
            Value::Str(comment),
        ],
    ) = (function, args)
    else {
        return Err(bad(function));
    };
    if !valid_file_path(path) || std::path::Path::new(path).extension() != Some("toml".as_ref()) {
        return Err(failed(format!("`{path}` is not a TOML file of the folder")));
    }
    let mut folder = worlds.plugin_folder(plugin).unwrap_or_default();
    let old = text(worlds, plugin, path)?.unwrap_or_default();
    let added = crate::config::add_key(&old, key, value, comment)
        .map_err(|e| failed(format!("{path}: {e}")))?;
    let Some(new) = added else {
        return Ok(Value::Bool(false));
    };
    folder.files.insert(path.clone(), new.clone().into_bytes());
    let bytes: u64 = folder.files.values().map(|f| f.len() as u64).sum();
    if bytes > MAX_BYTES || folder.files.len() > MAX_FILES {
        return Err(failed("the folder is full".to_owned()));
    }
    let values = (path == CONFIG)
        .then(|| crate::config::plugin_values(&new))
        .transpose()
        .map_err(failed)?;
    worlds.change_plugin_folder(&FolderChange {
        plugin: plugin.to_owned(),
        files: [(path.clone(), Some(new.into_bytes()))].into(),
        values,
    });
    worlds.queue_folder_write(FolderWrite {
        plugin: plugin.to_owned(),
        path: path.clone(),
        key: key.clone(),
        value: value.clone(),
        comment: comment.clone(),
    });
    Ok(Value::Bool(true))
}

fn no_file(path: &str) -> ContractError {
    failed(format!("no file `{path}`"))
}

/// A file of the folder as text, when there is one.
fn text(worlds: &Worlds, plugin: &str, path: &str) -> Result<Option<String>, ContractError> {
    worlds
        .plugin_file(plugin, path)
        .map(String::from_utf8)
        .transpose()
        .map_err(|e| failed(format!("{path}: {e}")))
}
