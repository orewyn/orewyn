//! The host contracts `host:settings/read` and `write`: the values and files of
//! a plugin's folder.

use orewyn_shared::world::db::encode;

use crate::kernel::{Edited, FolderWrite, PluginFolder, Worlds};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::valid_file_path;

use crate::plugin::host::folders::{MAX_BYTES, MAX_FILES};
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
            crate::config::plugin_tree(path, &text)
                .map(|tree| Value::Bytes(encode(&tree)))
                .map_err(|e| failed(format!("{path}: {e}")))
        }
        // The one function of `host:settings/write`; the linker checks its permission.
        ("add", _) => add(worlds, plugin, function, args),
        (f, _) => Err(bad(f)),
    }
}

/// Answers one call of `host:settings/write`.
fn add(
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
    let folder = worlds.plugin_folder(plugin).unwrap_or_default();
    if set_in_another_format(&folder, path, key)? {
        return Ok(Value::Bool(false));
    }
    let old = text(worlds, plugin, path)?.unwrap_or_default();
    let added = crate::config::add_key(&old, key, value, comment)
        .map_err(|e| failed(format!("{path}: {e}")))?;
    let Some(new) = added else {
        return Ok(Value::Bool(false));
    };
    let others: u64 = folder
        .files
        .iter()
        .filter(|(p, _)| *p != path)
        .map(|(_, f)| f.len() as u64)
        .sum();
    let count = folder.files.len() + usize::from(!folder.files.contains_key(path));
    if others + new.len() as u64 > MAX_BYTES || count > MAX_FILES {
        return Err(failed("the folder is full".to_owned()));
    }
    worlds.add_folder_key(FolderWrite {
        plugin: plugin.to_owned(),
        path: path.clone(),
        key: key.clone(),
        value: value.clone(),
        comment: comment.clone(),
        edit,
    });
    Ok(Value::Bool(true))
}

/// Whether `path` is a settings file that the admin has in another format, which
/// holds `key`. Adding a key that it lacks would give the folder both.
fn set_in_another_format(
    folder: &PluginFolder,
    path: &str,
    key: &str,
) -> Result<bool, ContractError> {
    let settings = crate::config::SETTINGS_FILES;
    let other = settings
        .iter()
        .filter(|name| settings.contains(&path) && **name != path)
        .find_map(|name| folder.files.get_key_value(*name));
    let Some((name, bytes)) = other else {
        return Ok(false);
    };
    let tree = std::str::from_utf8(bytes)
        .ok()
        .and_then(|t| crate::config::plugin_tree(name, t).ok());
    if tree.is_some_and(|tree| tree.get(key).is_some()) {
        return Ok(true);
    }
    Err(failed(format!(
        "the admin's settings are in {name}, which no key is added to"
    )))
}

/// The file with the key, when it still lacks it and still fits.
fn edit(old: &str, write: &FolderWrite) -> Option<Edited> {
    let text = crate::config::add_key(old, &write.key, &write.value, &write.comment)
        .ok()
        .flatten()?;
    if text.len() as u64 > MAX_BYTES {
        return None;
    }
    let values = crate::config::SETTINGS_FILES
        .contains(&write.path.as_str())
        .then(|| crate::config::plugin_values(&write.path, &text).ok())
        .flatten();
    Some(Edited { text, values })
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
