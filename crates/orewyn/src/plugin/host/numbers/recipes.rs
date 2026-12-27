//! `host:recipes/read`: what the recipes of the instance make
//! ([ADR-0666](../../../../../../docs/adr/ADR-0666-plugins-ask-what-recipes-make.md)).

use wasmtime::component::{ComponentType, Lower};

use super::Import;
use crate::kernel::Worlds;
use crate::model::item::CookingKind;
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;

#[derive(ComponentType, Lower)]
#[component(record)]
struct WitCooked {
    becomes: Vec<u8>,
    time: u16,
    experience: f32,
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "cooking" => import.answer(|call, (kind, item): (String, String)| {
            let (worlds, _) = call.by();
            cooking(worlds, &kind, &item)
        }),
        _ => return None,
    })
}

/// `host:recipes/read.cooking`.
fn cooking(worlds: &Worlds, kind: &str, item: &str) -> Result<Option<WitCooked>, ContractError> {
    let kind = match kind {
        "smelting" => CookingKind::Smelting,
        "blasting" => CookingKind::Blasting,
        "smoking" => CookingKind::Smoking,
        "campfire_cooking" => CookingKind::Campfire,
        _ => return Err(failed(format!("no kind of cooking `{kind}`"))),
    };
    let data = worlds.item_data().map_err(failed)?;
    let item = host_items::kind(&data, item)?.id;
    let recipes = &data.recipes;
    Ok(recipes.cooking.get(&(kind, item)).map(|recipe| {
        let mut becomes = Vec::new();
        host_items::pack(&mut becomes, std::iter::once((0, &recipe.result)));
        WitCooked {
            becomes,
            time: recipe.time,
            experience: recipes
                .experience
                .get(&recipe.recipe)
                .copied()
                .unwrap_or(0.0),
        }
    }))
}
