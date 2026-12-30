//! The item of a totem animation that a plugin shows. The client takes the item from the
//! main hand if that has `death_protection`, so the held slot shows it while the animation
//! is told and then holds its own item again
//! ([ADR-3379](../../../../../docs/adr/ADR-3379-plugins-save-the-dying.md)).

use crate::model::item::ItemStack;
use crate::protocol::generated::play::clientbound::{EntityEvent, SetPlayerInventory};
use crate::protocol::generated::types::ItemStack as Wire;
use crate::protocol::{Nbt, NbtCompound, VarInt, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;

/// Vanilla's entity event of the totem's animation and sound.
const ANIMATION: i8 = 35;

/// Shows `item` as the totem of the client's own animation; `held` is what `slot` holds.
pub(super) async fn show(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity_id: i32,
    slot: u8,
    item: &str,
    held: Option<&ItemStack>,
) -> Result<(), EdgeError> {
    let name = item.strip_prefix("minecraft:").unwrap_or(item);
    let Some(id) = ctx.components.id("item", name) else {
        return Ok(());
    };
    let protects = NbtCompound::new().with(
        "minecraft:death_protection",
        Nbt::Compound(NbtCompound::new()),
    );
    let shown = Wire::Stack {
        count: VarInt(1),
        item: VarInt(id),
        components: ctx.components.patch(&protects),
    };
    let slot = VarInt(slot.into());
    io.send(&SetPlayerInventory { slot, item: shown }).await?;
    io.send(&EntityEvent {
        entity_id,
        event_id: ANIMATION,
    })
    .await?;
    let item = wire(&ctx.components, held);
    io.send(&SetPlayerInventory { slot, item }).await
}
