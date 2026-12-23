//! A click of a client on a slot: a menu answers in the edge, the kernel answers the rest.

use orewyn_model::ClientAction;
use orewyn_model::item::{ClickMode, SlotClick};
use orewyn_net::auth::session::Profile;
use orewyn_protocol::generated::play::serverbound::ContainerClick;
use orewyn_protocol::generated::types::ContainerInput;
use orewyn_protocol::marker;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::control::Control;
use crate::states::inbound::acted;

/// A click on a menu is undone at once; any other click goes to the kernel, which owns the
/// inventory.
pub(crate) async fn clicked(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    click: &ContainerClick,
) -> Result<(), EdgeError> {
    if control.menu.is_for(click.container.0) {
        let lower = &control.screens.lower;
        if let Some(click) = control
            .menu
            .clicked(io, &ctx.components, click, lower)
            .await?
        {
            acted(ctx, profile, ClientAction::MenuClick(click));
        }
        // The client may have moved something of its own, such as with the off hand key.
        return control.screens.resend_own(io).await;
    }
    let mode = match click.input {
        ContainerInput::Pickup => ClickMode::Pickup,
        ContainerInput::QuickMove => ClickMode::QuickMove,
        ContainerInput::Swap => ClickMode::Swap,
        ContainerInput::Clone => ClickMode::Clone,
        ContainerInput::Throw => ClickMode::Throw,
        ContainerInput::QuickCraft => ClickMode::QuickCraft,
        ContainerInput::PickupAll => ClickMode::PickupAll,
        _ => return Ok(()),
    };
    let click = SlotClick {
        window: click.container.0,
        slot: click.slot,
        button: click.button,
        mode,
        block: None,
    };
    acted(ctx, profile, ClientAction::ContainerClick(click));
    Ok(())
}
