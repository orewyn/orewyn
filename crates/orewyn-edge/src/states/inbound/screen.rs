//! What a client does on a screen: a container, a menu or a dialog.

use std::time::Instant;

use crate::model::{ClientAction, CustomClick};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::snbt;

use super::acted;
use crate::edge::context::EdgeContext;
use crate::edge::states::control::Control;

/// What a client does on a screen: a container, a menu or a dialog.
pub(super) fn screen(
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    packet: Serverbound,
) {
    match packet {
        Serverbound::ContainerButtonClick(c) => {
            let action = ClientAction::ContainerButton {
                window: c.container.0,
                button: c.button.0,
            };
            acted(ctx, profile, action);
        }
        Serverbound::ContainerSlotStateChanged(c) => {
            let action = ClientAction::ContainerSlotState {
                window: c.container.0,
                slot: c.slot.0,
                enabled: c.enabled,
            };
            acted(ctx, profile, action);
        }
        Serverbound::ContainerClose(c) => {
            if let Some(menu) = control.menu.closed(c.container.0) {
                acted(ctx, profile, ClientAction::MenuClosed(menu));
            } else {
                if control.screens.open() == Some(c.container.0) {
                    control.screens.forget();
                }
                acted(ctx, profile, ClientAction::ContainerClosed(c.container.0));
            }
        }
        Serverbound::CustomClickAction(c) => {
            if let Some(answer) = control.dialog.answered(&c) {
                acted(ctx, profile, ClientAction::DialogAnswer(answer));
            } else if let Some(click) = control.message_clicks.clicked(&c, Instant::now()) {
                acted(ctx, profile, ClientAction::MessageClick(click));
            } else if let Some(click) = custom_click(&c) {
                acted(ctx, profile, ClientAction::CustomClick(click));
            }
        }
        _ => {}
    }
}

/// The most bytes of a custom click's payload as SNBT that a plugin is handed.
const MAX_CLICK_PAYLOAD: usize = 32 * 1024;

/// A `custom` click that is none of the instance's own, as of a dialog of a data pack.
/// The client says what is in it.
fn custom_click(c: &CustomClickAction) -> Option<CustomClick> {
    let id = c.id.as_str();
    if id.starts_with("orewyn:") {
        return None;
    }
    let payload = c.payload.0.0.as_ref().map(snbt::write);
    let fits = payload
        .as_ref()
        .is_none_or(|p| p.len() <= MAX_CLICK_PAYLOAD);
    fits.then(|| CustomClick {
        id: id.to_owned(),
        payload,
        sign: None,
    })
}
