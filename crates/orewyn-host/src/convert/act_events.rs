//! The events of a player's other acts, from the kernel's types to the bindings.

use crate::kernel::events::wire::{ActCall, ExperienceCause, PlayerAct};

use super::client::block;
use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn act_to_wit(call: &ActCall) -> wit::Body {
    let player = handle_to_wit(call.player);
    wit::Body::Act(match &call.act {
        PlayerAct::StepOn { block: at, kind } => pe::PlayerAct::StepOnBlock(pe::StepAct {
            player,
            block: block(*at),
            type_: kind.clone(),
        }),
        PlayerAct::EditSign {
            block: at,
            front,
            lines,
        } => pe::PlayerAct::EditSign(pe::SignAct {
            player,
            block: block(*at),
            front: *front,
            lines: lines.clone(),
        }),
        PlayerAct::RenameItem { block: at, name } => pe::PlayerAct::RenameItem(pe::RenameAct {
            player,
            block: block(*at),
            name: name.clone(),
        }),
        PlayerAct::EditBook { slot, pages, title } => pe::PlayerAct::EditBook(pe::BookAct {
            player,
            slot: *slot,
            pages: pages.clone(),
            title: title.clone(),
        }),
        PlayerAct::TakeLecternBook { block: at, item } => {
            pe::PlayerAct::TakeLecternBook(pe::LecternAct {
                player,
                block: block(*at),
                item: item.clone(),
            })
        }
        PlayerAct::Enchant {
            block: at,
            item,
            button,
            level,
            cost,
        } => pe::PlayerAct::EnchantItem(pe::EnchantAct {
            player,
            block: block(*at),
            item: item.clone(),
            button: *button,
            level: *level,
            cost: *cost,
        }),
        PlayerAct::CreativeText {
            item,
            texts,
            dropped,
        } => pe::PlayerAct::CreativeText(pe::CreativeTextAct {
            player,
            item: item.clone(),
            texts: texts.clone(),
            dropped: *dropped,
        }),
        PlayerAct::Experience {
            amount,
            levels,
            cause,
        } => pe::PlayerAct::Experience(pe::ExperienceAct {
            player,
            amount: *amount,
            levels: *levels,
            cause: match cause {
                ExperienceCause::Orb => pe::ExperienceCause::Orb,
                ExperienceCause::Advancement => pe::ExperienceCause::Advancement,
                ExperienceCause::Plugin => pe::ExperienceCause::Plugin,
                ExperienceCause::Enchanting => pe::ExperienceCause::Enchanting,
                ExperienceCause::Anvil => pe::ExperienceCause::Anvil,
                ExperienceCause::Command => pe::ExperienceCause::Command,
            },
        }),
    })
}
