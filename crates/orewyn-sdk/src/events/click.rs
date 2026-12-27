//! The clicks of a client, from the bindings to the SDK's types, with what they hit.

use super::Raised;
use super::interaction::{PlayerDig, PlayerSwing, PlayerUseItem, PlayerUseOnBlock};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// The typed event of a swing, a dig or a use.
pub(super) fn raised(
    player: PlayerHandle,
    seq: u64,
    action: &pe::ClientAction,
    click: Option<pe::ClickFacts>,
) -> Raised {
    let click = click.unwrap_or(pe::ClickFacts {
        item: None,
        block: None,
        point: None,
        after_click: false,
    });
    let (item, block_id) = (click.item, click.block);
    match action {
        pe::ClientAction::Dig(d) => Raised::PlayerDig(PlayerDig {
            player,
            seq,
            stage: d.stage,
            block: [d.block.x, d.block.y, d.block.z].into(),
            face: d.face,
            item,
            block_id,
            point: click.point.map(|p| [p.x, p.y, p.z]).map(Into::into),
        }),
        pe::ClientAction::UseOnBlock(u) => Raised::PlayerUseOnBlock(PlayerUseOnBlock {
            player,
            seq,
            hand: u.hand,
            block: [u.block.x, u.block.y, u.block.z].into(),
            face: u.face,
            cursor: [u.cursor.x, u.cursor.y, u.cursor.z].into(),
            inside: u.inside,
            item,
            block_id,
        }),
        pe::ClientAction::UseItem(u) => Raised::PlayerUseItem(PlayerUseItem {
            player,
            seq,
            hand: u.hand,
            rotation: [u.rotation.yaw, u.rotation.pitch].into(),
            item,
            after_click: click.after_click,
        }),
        // The caller passes only the clicks above; a swing is what is left.
        _ => Raised::PlayerSwing(PlayerSwing { player, seq, item }),
    }
}
