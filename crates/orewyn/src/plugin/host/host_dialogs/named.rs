//! `show-named`: a dialog by its ID, of a data pack or of the dialog registry.

use crate::kernel::Worlds;
use crate::model::{DIALOG_LINK, PlayerCommand};
use crate::plugin::contracts::ContractError;
use orewyn_datapack::Showing;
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
    let showing = Showing {
        link: DIALOG_LINK,
        known: &|name| number(name).is_some(),
        tag: &|tag| dialogs.tags.get(tag).cloned(),
    };
    if let Some(found) = dialogs.packs.dialog(&name, &showing) {
        let encoded = found.map_err(failed)?.into_iter().map(|(name, dialog)| {
            let bytes = to_nbt_bytes(&dialog)
                .ok_or_else(|| failed(format!("the dialog `{name}` is empty")))?;
            Ok((name, bytes))
        });
        return encoded
            .collect::<Result<_, _>>()
            .map(PlayerCommand::ShowInlineDialog);
    }
    number(&name)
        .and_then(|at| i32::try_from(at).ok())
        .map(PlayerCommand::ShowRegistryDialog)
        .ok_or_else(|| failed(format!("there is no dialog `{name}`")))
}
