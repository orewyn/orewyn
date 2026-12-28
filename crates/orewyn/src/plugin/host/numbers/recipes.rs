//! `host:recipes/read`: what the recipes of the instance make
//! ([ADR-0666](../../../../../../docs/adr/ADR-0666-plugins-ask-what-recipes-make.md)).

use wasmtime::component::{ComponentType, Lower};

use super::Import;
use crate::kernel::{Worlds, craft_grid};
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

#[derive(ComponentType, Lower)]
#[component(record)]
struct WitCrafted {
    becomes: Vec<u8>,
    remainders: Vec<u8>,
}

/// Defines one function of the contract.
pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "cooking" => import.answer(|call, (kind, item): (String, String)| {
            let (worlds, _) = call.by();
            cooking(worlds, &kind, &item)
        }),
        "crafting" => import.answer(|call, (grid, width): (Vec<u8>, u8)| {
            let (worlds, _) = call.by();
            crafting(worlds, &grid, width)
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

/// `host:recipes/read.crafting`.
fn crafting(worlds: &Worlds, grid: &[u8], width: u8) -> Result<Option<WitCrafted>, ContractError> {
    let data = worlds.item_data().map_err(failed)?;
    let grid = host_items::read(&data, grid, None)?;
    let made = craft_grid(&data, &grid, width).map_err(failed)?;
    Ok(made.map(|(stack, left)| {
        let mut answer = WitCrafted {
            becomes: Vec::new(),
            remainders: Vec::new(),
        };
        host_items::pack(&mut answer.becomes, std::iter::once((0, &stack)));
        host_items::pack(&mut answer.remainders, left.iter().map(|(i, s)| (*i, s)));
        answer
    }))
}
