//! The recipe book: what the client sends about it, and the packets that fill it.

use crate::model::ClientAction;
use crate::model::item::{
    BookCategory, BookKind, BookRecipe, BookSettings, BookUpdate, Look, PlaceRecipe,
};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::{
    PlaceGhostRecipe, RecipeBookAdd, RecipeBookRemove, RecipeBookSettings,
};
use crate::protocol::generated::types::{
    RecipeBookAddEntry, RecipeBookType, RecipeBookTypeSettings, RecipeDisplay, RecipeDisplayEntry,
    SlotDisplay,
};
use crate::protocol::{IdSet, PrefixedVec, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::window::template;

/// What a packet about the recipe book asks of the instance.
pub(super) fn action(packet: &Serverbound) -> Option<ClientAction> {
    Some(match packet {
        Serverbound::PlaceRecipe(p) => ClientAction::PlaceRecipe(PlaceRecipe {
            window: p.container.0,
            recipe: u32::try_from(p.recipe.0).ok()?,
            max: p.use_max_items,
            slot: 0,
            block: None,
        }),
        Serverbound::RecipeBookChangeSettings(c) => ClientAction::BookSettings {
            book: match c.book {
                RecipeBookType::Crafting => BookKind::Crafting,
                RecipeBookType::Furnace => BookKind::Furnace,
                RecipeBookType::BlastFurnace => BookKind::BlastFurnace,
                RecipeBookType::Smoker => BookKind::Smoker,
            },
            open: c.open,
            filtering: c.filtering,
        },
        Serverbound::RecipeBookSeenRecipe(s) => {
            ClientAction::RecipeSeen(u32::try_from(s.recipe.0).ok()?)
        }
        _ => return None,
    })
}

/// The ID of `minecraft:dye` in the data component type registry.
const DYE: i32 = 47;

/// The ID in vanilla's recipe book category registry.
const fn category(category: BookCategory) -> i32 {
    use BookCategory as C;
    match category {
        C::CraftingBuildingBlocks => 0,
        C::CraftingRedstone => 1,
        C::CraftingEquipment => 2,
        C::CraftingMisc => 3,
        C::FurnaceFood => 4,
        C::FurnaceBlocks => 5,
        C::FurnaceMisc => 6,
        C::BlastFurnaceBlocks => 7,
        C::BlastFurnaceMisc => 8,
        C::SmokerFood => 9,
    }
}

fn list<T, const N: usize>(items: Vec<T>) -> Result<PrefixedVec<T, N>, EdgeError> {
    PrefixedVec::new(items).map_err(|_| EdgeError::Setup("too many recipes".into()))
}

fn item(id: i32) -> SlotDisplay {
    SlotDisplay::Item { item: VarInt(id) }
}

fn potion(display: SlotDisplay) -> SlotDisplay {
    SlotDisplay::WithAnyPotion {
        display: Box::new(display),
    }
}

/// The slots of a recipe, as the client draws them.
fn display(recipe: &BookRecipe) -> Result<RecipeDisplay, EdgeError> {
    let mut slots: Vec<SlotDisplay> = recipe
        .ingredients
        .iter()
        .map(|cell| match cell {
            None => SlotDisplay::Empty,
            Some(items) => match (items.first(), items.len()) {
                (Some(&only), 1) => item(only),
                _ => SlotDisplay::Tag {
                    items: IdSet::Ids(items.iter().copied().collect()),
                },
            },
        })
        .collect();
    let stack = SlotDisplay::ItemStack {
        stack: template(recipe.result.0, recipe.result.1),
    };
    let result = match recipe.look {
        Look::Plain => stack,
        Look::Potion { source } => {
            if let Some(slot) = slots.get_mut(source) {
                *slot = potion(slot.clone());
            }
            potion(stack)
        }
        // The dye stands second, the thing that it colours first.
        Look::Dyed => match slots.as_slice() {
            [target, dye] => {
                let dye = SlotDisplay::OnlyWithComponent {
                    source: Box::new(dye.clone()),
                    component: VarInt(DYE),
                };
                let target = Box::new(target.clone());
                if let Some(slot) = slots.get_mut(1) {
                    *slot = dye.clone();
                }
                SlotDisplay::Dyed {
                    dye: Box::new(dye),
                    target,
                }
            }
            _ => stack,
        },
    };
    let crafting_station = item(recipe.station);
    if let Some(heat) = recipe.heat {
        return Ok(RecipeDisplay::Furnace {
            ingredient: slots.into_iter().next().unwrap_or(SlotDisplay::Empty),
            fuel: SlotDisplay::AnyFuel,
            result,
            crafting_station,
            duration: VarInt(heat.time.into()),
            experience: heat.experience,
        });
    }
    let ingredients = list(slots)?;
    Ok(match recipe.shape {
        Some((width, height)) => RecipeDisplay::CraftingShaped {
            width: VarInt(width.into()),
            height: VarInt(height.into()),
            ingredients,
            result,
            crafting_station,
        },
        None => RecipeDisplay::CraftingShapeless {
            ingredients,
            result,
            crafting_station,
        },
    })
}

fn entry(
    id: u32,
    recipe: &BookRecipe,
    toast: bool,
    highlight: bool,
) -> Result<RecipeBookAddEntry, EdgeError> {
    let group = recipe.group.and_then(|g| i32::try_from(g).ok());
    let needs = recipe.ingredients.iter().flatten();
    let needs = needs.map(|items| IdSet::Ids(items.iter().copied().collect()));
    Ok(RecipeBookAddEntry {
        contents: RecipeDisplayEntry {
            id: VarInt(i32::try_from(id).unwrap_or(i32::MAX)),
            display: display(recipe)?,
            group: VarInt(group.map_or(0, |g| g.saturating_add(1))),
            category: VarInt(category(recipe.category)),
            crafting_requirements: Some(list(needs.collect())?),
        },
        flags: i8::from(toast) | (i8::from(highlight) << 1),
    })
}

fn settings(s: BookSettings) -> RecipeBookTypeSettings {
    RecipeBookTypeSettings {
        open: s.open,
        filtering: s.filtering,
    }
}

/// Sends the client one change of its book.
pub(super) async fn send(io: &mut Io<marker::Play>, update: BookUpdate) -> Result<(), EdgeError> {
    match update {
        BookUpdate::Settings([crafting, furnace, blast_furnace, smoker]) => {
            io.send(&RecipeBookSettings {
                crafting: settings(crafting),
                furnace: settings(furnace),
                blast_furnace: settings(blast_furnace),
                smoker: settings(smoker),
            })
            .await
        }
        BookUpdate::Add { entries, replace } => {
            let entries = entries
                .iter()
                .map(|(id, recipe, toast, highlight)| entry(*id, recipe, *toast, *highlight))
                .collect::<Result<_, _>>()?;
            io.send(&RecipeBookAdd {
                entries: list(entries)?,
                replace,
            })
            .await
        }
        BookUpdate::Remove(ids) => {
            let ids = ids.into_iter().filter_map(|id| i32::try_from(id).ok());
            io.send(&RecipeBookRemove {
                recipes: list(ids.map(VarInt).collect())?,
            })
            .await
        }
        BookUpdate::Ghost { window, recipe } => {
            io.send(&PlaceGhostRecipe {
                container_id: VarInt(window),
                recipe: display(&recipe)?,
            })
            .await
        }
    }
}
