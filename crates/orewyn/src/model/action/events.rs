//! The events that the actions of clients raise.

use super::ClientAction;

impl ClientAction {
    /// The event that plugins subscribe to, if this action raises one.
    #[must_use]
    pub const fn event(&self) -> Option<&'static str> {
        match self {
            Self::Move(_) => Some("orewyn:player/move"),
            Self::VehicleMove(_) => Some("orewyn:player/vehicle-move"),
            Self::Pong(_) => Some("orewyn:player/pong"),
            Self::Connection(_) => Some("orewyn:player/connection"),
            Self::Swing => Some("orewyn:player/swing"),
            Self::SwapHands => Some("orewyn:player/swap-hands"),
            Self::Attack { .. } => Some("orewyn:player/attack"),
            Self::UseEntity { .. } => Some("orewyn:player/interact-entity"),
            Self::Dig(_) => Some("orewyn:player/dig"),
            Self::UseOnBlock(_) => Some("orewyn:player/use-on-block"),
            Self::UseItem(_) => Some("orewyn:player/use-item"),
            Self::HeldSlot(_) => Some("orewyn:player/held-slot"),
            Self::Payload(_) => Some("orewyn:player/payload"),
            Self::MenuClick(_) => Some("orewyn:player/menu-click"),
            Self::MenuClosed(_) => Some("orewyn:player/menu-closed"),
            Self::MenuText(_) => Some("orewyn:player/menu-text"),
            Self::CommandSuggest(_) => Some("orewyn:player/command-suggest"),
            Self::DialogAnswer(_) => Some("orewyn:player/dialog-answer"),
            Self::SignAnswer(_) => Some("orewyn:player/sign-answer"),
            Self::MessageClick(_) => Some("orewyn:player/message-click"),
            Self::ContainerClick(_) | Self::PlaceRecipe(_) => Some("orewyn:player/container-click"),
            Self::ContainerOpen(_) => Some("orewyn:player/container-open"),
            Self::ContainerCraft(_) => Some("orewyn:player/container-craft"),
            Self::ContainerDrag(_) => Some("orewyn:player/container-drag"),
            Self::ContainerClose(_) => Some("orewyn:player/container-close"),
            Self::ResourcePack(_) => Some("orewyn:player/resource-pack"),
            Self::Chat(_) => Some("orewyn:player/chat"),
            Self::Command(_) | Self::SignCommand(_) => Some("orewyn:player/command"),
            Self::CustomClick(_) => Some("orewyn:player/custom-click"),
            Self::Confirmed(_)
            | Self::RequestStatistics
            | Self::Respawn
            | Self::Suggest { .. }
            | Self::CreativeSlot { .. }
            | Self::ContainerClosed(_)
            | Self::ContainerButton { .. }
            | Self::AnvilName(_)
            | Self::SetBeacon { .. }
            | Self::SelectTrade(_)
            | Self::SetTestBlock { .. }
            | Self::TestInstance { .. }
            | Self::SetStructureBlock(_)
            | Self::SignText(_)
            | Self::EditBook { .. }
            | Self::Jigsaw(_)
            | Self::ContainerSlotState { .. }
            | Self::BookSettings { .. }
            | Self::RecipeSeen(_)
            | Self::Drop { .. }
            | Self::Spectate(_)
            | Self::TeleportToEntity(_)
            | Self::ReleaseItem
            | Self::Stab
            | Self::PickBlock { .. } => None,
        }
    }

    pub(super) fn is_finite(&self) -> bool {
        match self {
            Self::Move(m) => {
                m.position.is_none_or(|p| p.iter().all(|v| v.is_finite()))
                    && m.rotation.is_none_or(|r| r.iter().all(|v| v.is_finite()))
            }
            Self::VehicleMove(m) => {
                m.to.position.iter().all(|v| v.is_finite())
                    && m.to.yaw.is_finite()
                    && m.to.pitch.is_finite()
            }
            Self::UseOnBlock(u) => u.cursor.iter().all(|v| v.is_finite()),
            Self::UseItem(u) => u.rotation.iter().all(|v| v.is_finite()),
            _ => true,
        }
    }
}
