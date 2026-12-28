//! `show-named`: a dialog by its ID, of a data pack or of the dialog registry.

use crate::kernel::Worlds;
use crate::model::PlayerCommand;
use crate::plugin::contracts::ContractError;
use orewyn_storage::json::to_nbt_bytes;

use super::reader::failed;

/// What shows the dialog `name`.
pub(super) fn command(worlds: &Worlds, name: &str) -> Result<PlayerCommand, ContractError> {
    let dialogs = worlds
        .dialogs()
        .ok_or_else(|| failed("this instance has no dialogs"))?;
    let name = if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    };
    let number = |name: &str| dialogs.registry.iter().position(|d| d == name);
    // The client has the tags of vanilla's dialogs.
    let known = |name: &str| name.starts_with("#minecraft:") || number(name).is_some();
    if let Some(dialog) = dialogs.packs.dialog(&name, &known) {
        let bytes = to_nbt_bytes(&dialog.map_err(failed)?)
            .ok_or_else(|| failed(format!("the dialog `{name}` is empty")))?;
        return Ok(PlayerCommand::ShowInlineDialog(bytes));
    }
    number(&name)
        .and_then(|at| i32::try_from(at).ok())
        .map(PlayerCommand::ShowRegistryDialog)
        .ok_or_else(|| failed(format!("there is no dialog `{name}`")))
}
