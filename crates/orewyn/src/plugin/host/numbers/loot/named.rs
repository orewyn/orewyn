//! `host:loot/tables.test` and `modify`: the predicates and item modifiers that a plugin
//! names.

use orewyn_model::wire::nbt::path::NbtPath;
use orewyn_model::wire::nbt::{Nbt, snbt};
use orewyn_shared::world::loot::{AskedLoot, AskedReads, LootBook, LootStack, Named, Refused};

use super::context::{Asked, Context, in_world};
use super::reads::{Sky, Stored};
use crate::kernel::Worlds;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;
use crate::plugin::host::numbers::{Id, Import, handle};
use orewyn_storage::json::to_json;

/// The arguments of `modify`: the world, the item modifier, the stacks, the context and
/// the seed.
type Modify = (Id, String, Vec<u8>, Context, i64);

/// The arguments of `integer` and `float`: the world, the number provider, the context, the
/// score holder and the seed.
type Compute = (Id, String, Context, Option<String>, i64);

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
        "integer" => import.answer(|call, (world, text, context, holder, seed): Compute| {
            let (worlds, by) = call.by();
            let text = written(&text);
            let asked = Asked {
                plugin: by.plugin,
                table: &text,
                context: &context,
                seed,
            };
            let kind = Named::IntProvider;
            compute(
                worlds,
                handle(world),
                &asked,
                kind,
                holder.as_deref(),
                |b, l, s| b.int(l, s),
            )
        }),
        "float" => import.answer(|call, (world, text, context, holder, seed): Compute| {
            let (worlds, by) = call.by();
            let text = written(&text);
            let asked = Asked {
                plugin: by.plugin,
                table: &text,
                context: &context,
                seed,
            };
            let kind = Named::FloatProvider;
            compute(
                worlds,
                handle(world),
                &asked,
                kind,
                holder.as_deref(),
                |b, l, s| b.float(l, s),
            )
        }),
        _ => return None,
    })
}

/// A written provider as JSON: SNBT is turned into it. A name stays as it is.
fn written(text: &str) -> String {
    let snbt = snbt::parse(text).ok();
    let json = snbt.map(|c| to_json(&Nbt::Compound(c)).to_string());
    json.unwrap_or_else(|| text.to_owned())
}

fn compute<T>(
    worlds: &Worlds,
    world: Handle,
    asked: &Asked<'_>,
    kind: Named,
    holder: Option<&str>,
    f: impl FnOnce(&dyn LootBook, AskedLoot<'_>, AskedReads<'_>) -> Result<T, Refused>,
) -> Result<T, ContractError> {
    in_world(worlds, world, asked, Some(kind), |book, _, loot| {
        let board = worlds.scoreboard().map_err(failed)?;
        let score = |holder: &str, objective: &str| board.score(holder, objective).map(|s| s.value);
        let stored = Stored::default();
        let storage = |id: &str, path: &NbtPath| stored.number(worlds, id, path);
        let sky = Sky::read(worlds, world, &loot, asked)?;
        let reads = AskedReads {
            holder,
            score: &score,
            storage: &storage,
            environment: sky.asked(),
        };
        f(book, loot, reads).map_err(failed)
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
