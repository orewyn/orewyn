//! The list of a villager's screen.

use crate::model::item::{ItemStack, MerchantScreen, Offer};
use crate::protocol::generated::play::clientbound::MerchantOffers;
use crate::protocol::generated::types::{ItemCost, ItemStack as Wire, MerchantOffer};
use crate::protocol::{PrefixedVec, VarInt, marker};

use crate::edge::components::ComponentCodec;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::items::wire;

pub(super) async fn send(
    io: &mut Io<marker::Play>,
    codec: &ComponentCodec,
    id: i32,
    screen: &MerchantScreen,
    restocks: bool,
) -> Result<(), EdgeError> {
    let offers = screen.offers.iter().map(|o| offer(codec, o)).collect();
    let too_long = |_| EdgeError::Setup("merchant offers".into());
    io.send(&MerchantOffers {
        container_id: VarInt(id),
        offers: PrefixedVec::new(offers).map_err(too_long)?,
        villager_level: VarInt(i32::try_from(screen.level).unwrap_or(1)),
        villager_xp: VarInt(screen.xp),
        // A trader of level 0 has no level bar.
        show_progress: screen.level > 0,
        can_restock: restocks,
    })
    .await
}

fn offer(codec: &ComponentCodec, offer: &Offer) -> MerchantOffer {
    MerchantOffer {
        cost_a: cost(codec, &offer.cost),
        result: wire(codec, Some(&offer.result)),
        cost_b: offer.cost_b.as_ref().map(|c| cost(codec, c)),
        out_of_stock: offer.out_of_stock(),
        uses: offer.uses,
        max_uses: offer.max_uses,
        xp: offer.xp,
        special_price_diff: offer.special_price,
        price_multiplier: offer.price_multiplier,
        demand: offer.demand,
    }
}

/// The base cost, which the client raises by demand itself.
fn cost(codec: &ComponentCodec, stack: &ItemStack) -> ItemCost {
    let components = match wire(codec, Some(stack)) {
        Wire::Stack { components, .. } => components.changes.added,
        Wire::Empty => Vec::new(),
    };
    ItemCost {
        item: VarInt(stack.kind.id),
        count: VarInt(stack.count.into()),
        components: PrefixedVec::new(components).unwrap_or_default(),
    }
}
