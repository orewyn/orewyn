//! `host:loot/tables.test` and `modify`: the predicates and item modifiers that a plugin
//! names.

use orewyn_shared::world::loot::{LootStack, Named};

use super::context::{Asked, Context, in_world};
use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;
use crate::plugin::host::numbers::{Id, Import, handle};

/// The arguments of `modify`: the world, the item modifier, the stacks, the context and
/// the seed.
type Modify = (Id, String, Vec<u8>, Context, i64);

pub(super) fn link(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    Some(match import.function {
        "test" => import.answer(
            |call, (world, name, context, seed): (Id, String, Context, i64)| {
                let (worlds, by) = call.by();
                let asked = Asked {
                    plugin: by.plugin,
                    table: &name,
                    context: &context,
                    seed,
                };
                test(worlds, handle(world), &asked)
            },
        ),
        "modify" => import.answer(|call, (world, name, stacks, context, seed): Modify| {
            let (worlds, by) = call.by();
            let asked = Asked {
                plugin: by.plugin,
                table: &name,
                context: &context,
                seed,
            };
            modify(worlds, handle(world), &stacks, &asked)
        }),
        _ => return None,
    })
}

fn test(worlds: &Worlds, world: Handle, asked: &Asked<'_>) -> Result<bool, ContractError> {
    in_world(
        worlds,
        world,
        asked,
        Some(Named::Predicate),
        |book, _, loot| book.test(loot).map_err(failed),
    )
}

/// Applies an item modifier to packed stacks, which keep their slots.
fn modify(
    worlds: &Worlds,
    world: Handle,
    stacks: &[u8],
    asked: &Asked<'_>,
) -> Result<Vec<u8>, ContractError> {
    let named = Some(Named::Modifier);
    in_world(worlds, world, asked, named, |book, data, loot| {
        let Some(format) = &data.format else {
            return Err(failed("this instance has no item format"));
        };
        let held: Vec<_> = host_items::read(data, stacks, None)?
            .into_iter()
            .filter_map(|(slot, stack)| Some((slot, stack?)))
            .collect();
        let before: Vec<_> = held
            .iter()
            .map(|(_, stack)| LootStack {
                count: i32::from(stack.count),
                components: format.components_json(stack),
                item: stack.kind.name.clone(),
            })
            .collect();
        let after = book.modify(loot, &before).map_err(failed)?;
        let changed: Vec<_> = held
            .iter()
            .zip(&after)
            .filter_map(|((slot, old), new)| {
                let new = format.changed_stack(
                    &data.table,
                    old,
                    &new.item,
                    new.count,
                    &new.components,
                )?;
                Some((*slot, new))
            })
            .collect();
        let mut out = Vec::new();
        host_items::pack(&mut out, changed.iter().map(|(slot, s)| (*slot, s)));
        Ok(out)
    })
}
