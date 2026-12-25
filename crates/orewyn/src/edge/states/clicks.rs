//! A click of a client on a slot: a menu answers in the edge, the kernel answers the rest.

use crate::model::ClientAction;
use crate::model::item::{ClickMode, SlotClick};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::serverbound::{ContainerClick, RenameItem};
use crate::protocol::generated::types::ContainerInput;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::inbound::acted;
use crate::edge::states::menu::anvil_name;

/// A text typed in an anvil menu goes to the plugins, and the contents go again. Without a
/// menu it is the name field of an anvil block, which the kernel owns.
pub(crate) async fn typed(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    packet: &RenameItem,
) -> Result<(), EdgeError> {
    if !control.menu.is_open() {
        if let Some(name) = anvil_name(&packet.name) {
            acted(ctx, profile, ClientAction::AnvilName(name));
        }
        return Ok(());
    }
    let lower = &control.screens.lower;
    let typed = control.menu.typed(io, &ctx.components, &packet.name, lower);
    if let Some(text) = typed.await? {
        acted(ctx, profile, ClientAction::MenuText(text));
    }
    Ok(())
}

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
