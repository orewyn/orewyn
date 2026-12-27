//! `interact`: one handler for every click on a block or on air, and for stepping on a
//! block that reacts. It is made of `swing`, `dig`, `use-on-block`, `use-item` and
//! `step-on-block`, which stay for those who want one of them.

use alloc::string::String;

use super::act::ACT_FIELDS;
use super::decisions::{Cancellable, FieldDef};
use super::interaction::{BlockFace, DigStage, Hand};
use super::{Event, Raised};
use crate::handles::PlayerHandle;

/// What a player did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InteractAction {
    /// The attack key on a block.
    LeftClickBlock,
    /// The attack key on nothing.
    LeftClickAir,
    /// The use key on a block.
    RightClickBlock,
    /// The use key with no block in reach.
    RightClickAir,
    /// A step onto a pressure plate or a tripwire, or a landing that tramples farmland.
    StepOn,
}

/// A click or a step. `#[orewyn::interact]` handlers get it, once for each hand of a click. A
/// cancel stops the act.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerInteract {
    /// The player.
    pub player: PlayerHandle,
    /// What it did.
    pub action: InteractAction,
    /// The hand of a click. `None` for a step.
    pub hand: Option<Hand>,
    /// The ID of the item in that hand. `None` for an empty hand or a step.
    pub item: Option<String>,
    /// The block `[x, y, z]`. `None` on air.
    pub block: Option<[i32; 3]>,
    /// The ID of the block.
    pub block_id: Option<String>,
    /// The face that the click hit. `None` on air or for a step.
    pub face: Option<BlockFace>,
    /// The point that the click hit, in the world. `None` on air or for a step.
    pub point: Option<[f64; 3]>,
}

impl PlayerInteract {
    fn air(player: PlayerHandle, action: InteractAction, hand: Hand, item: Option<String>) -> Self {
        Self {
            player,
            action,
            hand: Some(hand),
            item,
            block: None,
            block_id: None,
            face: None,
            point: None,
        }
    }

    /// The interaction that `raised` is, if it is one: the start of a dig, a swing, a use or
    /// a step. A use of an item that only follows a click on a block is none.
    #[must_use]
    pub fn of(raised: &Raised) -> Option<Self> {
        Some(match raised {
            Raised::PlayerSwing(e) => Self::air(
                e.player,
                InteractAction::LeftClickAir,
                Hand::Main,
                e.item.clone(),
            ),
            Raised::PlayerDig(e) if e.stage == DigStage::Start => Self {
                block: Some(e.block),
                block_id: e.block_id.clone(),
                face: Some(e.face),
                point: e.point,
                ..Self::air(
                    e.player,
                    InteractAction::LeftClickBlock,
                    Hand::Main,
                    e.item.clone(),
                )
            },
            Raised::PlayerUseOnBlock(e) => Self {
                block: Some(e.block),
                block_id: e.block_id.clone(),
                face: Some(e.face),
                point: Some(core::array::from_fn(|i| {
                    f64::from(e.block[i]) + e.cursor[i]
                })),
                ..Self::air(
                    e.player,
                    InteractAction::RightClickBlock,
                    e.hand,
                    e.item.clone(),
                )
            },
            Raised::PlayerUseItem(e) if !e.after_click => Self::air(
                e.player,
                InteractAction::RightClickAir,
                e.hand,
                e.item.clone(),
            ),
            Raised::PlayerStepOnBlock(e) => Self {
                player: e.player,
                action: InteractAction::StepOn,
                hand: None,
                item: None,
                block: Some(e.block),
                block_id: Some(e.block_id.clone()),
                face: None,
                point: None,
            },
            _ => return None,
        })
    }
}

impl Event for PlayerInteract {
    const NAME: &'static str = "orewyn:player/interact";

    // It is made from other events, so there is none to borrow.
    fn from_raised(_: &Raised) -> Option<&Self> {
        None
    }
}

impl Cancellable for PlayerInteract {
    const FIELDS: &'static [FieldDef] = ACT_FIELDS;
}
