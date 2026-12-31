//! The other acts of a player, from the bindings to the SDK's types.

use super::Raised;
use super::act::{
    PlayerCreativeText, PlayerEditBook, PlayerEditSign, PlayerEnchantItem, PlayerExperience,
    PlayerRenameItem, PlayerStepOnBlock, PlayerTakeLecternBook,
};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// The typed event of an act.
pub(super) fn act(act: pe::PlayerAct) -> Raised {
    let at = |b: pe::BlockPosition| [b.x, b.y, b.z];
    let player = PlayerHandle::from_wit;
    match act {
        pe::PlayerAct::StepOnBlock(a) => Raised::PlayerStepOnBlock(PlayerStepOnBlock {
            player: player(a.player),
            block: at(a.block).into(),
            block_id: a.type_,
        }),
        pe::PlayerAct::EditSign(a) => {
            let mut lines = a.lines.into_iter();
            Raised::PlayerEditSign(PlayerEditSign {
                player: player(a.player),
                block: at(a.block).into(),
                front: a.front,
                lines: core::array::from_fn(|_| lines.next().unwrap_or_default()),
            })
        }
        pe::PlayerAct::RenameItem(a) => Raised::PlayerRenameItem(PlayerRenameItem {
            player: player(a.player),
            block: at(a.block).into(),
            name: a.name,
        }),
        pe::PlayerAct::EditBook(a) => Raised::PlayerEditBook(PlayerEditBook {
            player: player(a.player),
            slot: a.slot,
            pages: a.pages,
            title: a.title,
        }),
        pe::PlayerAct::TakeLecternBook(a) => Raised::PlayerTakeLecternBook(PlayerTakeLecternBook {
            player: player(a.player),
            block: at(a.block).into(),
            item: a.item,
        }),
        pe::PlayerAct::EnchantItem(a) => Raised::PlayerEnchantItem(PlayerEnchantItem {
            player: player(a.player),
            block: at(a.block).into(),
            item: a.item,
            button: a.button,
            level: a.level,
            cost: a.cost,
        }),
        pe::PlayerAct::CreativeText(a) => Raised::PlayerCreativeText(PlayerCreativeText {
            player: player(a.player),
            item: a.item,
            texts: a.texts,
            dropped: a.dropped,
        }),
        pe::PlayerAct::Experience(a) => Raised::PlayerExperience(PlayerExperience {
            player: player(a.player),
            amount: a.amount,
            levels: a.levels,
            cause: a.cause,
        }),
    }
}
