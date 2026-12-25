//! Packets from the client in the play state: the answers that cannot wait, and what the
//! kernel is told.

use std::time::Instant;

use crate::edge::states::health::Refused;
use crate::model::Meter;
use crate::model::{Acted, ClientAction, ClientChange, ClientInfo, CustomClick, Movement};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::serverbound::CustomClickAction;
use crate::protocol::generated::types::MoveFlags;
use crate::protocol::marker;
use crate::protocol::snbt;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::chat::{ChatGate, Screened};
use crate::edge::states::clicks::{clicked, typed};
use crate::edge::states::client_info;
use crate::edge::states::control::Control;
use crate::edge::states::interact;
use crate::edge::states::recipe_book;
use crate::edge::states::{jigsaw_block, sign, structure_block, testing};

/// Answers a packet that needs an answer at once, and screens chat and commands with `gate`
/// for a player who is an operator or not. Returns the translation key to disconnect the
/// client with, if it must go.
pub(super) async fn answer(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    (gate, operator): (&mut ChatGate, bool),
    control: &mut Control,
    packet: &Serverbound,
) -> Result<Option<&'static str>, EdgeError> {
    match gate.screen(packet, operator) {
        Some(Screened::Kick(key)) => return Ok(Some(key)),
        Some(Screened::Act(action)) => {
            acted(ctx, profile, action);
        }
        None => {}
    }
    if let Serverbound::ResourcePack(p) = packet
        && let Some((status, refused)) = control.packs.answered(p)
    {
        acted(ctx, profile, ClientAction::ResourcePack(status));
        if refused {
            return Ok(Some("multiplayer.requiredTexturePrompt.disconnect"));
        }
    }
    // A click on a menu needs an answer at once too: it is undone.
    if let Serverbound::ContainerClick(c) = packet {
        clicked(io, ctx, profile, control, c).await?;
    }
    if let Serverbound::RenameItem(r) = packet {
        typed(io, ctx, profile, control, r).await?;
    }
    Ok(None)
}

/// Handles one packet from the client.
pub(super) fn incoming(
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    info: &mut ClientInfo,
    (pending, meter): (&mut Option<(i64, Instant)>, &Meter),
    packet: Serverbound,
) -> Option<Refused> {
    let me = profile.id;
    match packet {
        Serverbound::KeepAlive(k) => {
            if let Some((id, sent)) = *pending
                && id == k.id
            {
                *pending = None;
                let ms = u32::try_from(sent.elapsed().as_millis()).unwrap_or(u32::MAX);
                meter.answered(ms);
                ctx.link.client(me, ClientChange::Latency(ms));
            } else {
                return Some(Refused::UnaskedReply);
            }
        }
        Serverbound::AcceptTeleportation(t) => {
            if let Some(n) = control.confirmed(t.id.0) {
                acted(ctx, profile, ClientAction::Confirmed(n));
            }
        }
        p @ (Serverbound::ContainerButtonClick(_)
        | Serverbound::ContainerSlotStateChanged(_)
        | Serverbound::ContainerClose(_)
        | Serverbound::CustomClickAction(_)) => screen(ctx, profile, control, p),
        Serverbound::ChunkBatchReceived(b) => control.chunks.acked(b.chunks_per_tick),
        Serverbound::Pong(p) => {
            acted(ctx, profile, ClientAction::Pong(p.id));
        }
        Serverbound::MovePlayerPos(_)
        | Serverbound::MovePlayerPosRot(_)
        | Serverbound::MovePlayerRot(_)
        | Serverbound::MovePlayerStatusOnly(_)
            if !control.takes_moves() =>
        {
            return Some(Refused::StaleMove);
        }
        Serverbound::MovePlayerPos(p) => {
            return moved(ctx, profile, Some([p.x, p.y, p.z]), None, &p.flags);
        }
        Serverbound::MovePlayerPosRot(p) => {
            let turned = Some([p.y_rot, p.x_rot]);
            return moved(ctx, profile, Some([p.x, p.y, p.z]), turned, &p.flags);
        }
        Serverbound::MovePlayerRot(p) => {
            return moved(ctx, profile, None, Some([p.y_rot, p.x_rot]), &p.flags);
        }
        Serverbound::MovePlayerStatusOnly(p) => {
            return moved(ctx, profile, None, None, &p.flags);
        }
        Serverbound::ClientInformation(c) => {
            // Only a change goes to the kernel: the same settings again cost nothing.
            let before = info.clone();
            client_info::options(info, &c.information);
            if *info != before {
                ctx.roster.set_listing(me, info.allows_listing);
                ctx.link.client(me, ClientChange::Info(info.clone()));
            }
        }
        Serverbound::PlayerAbilities(a) => {
            ctx.link.client(me, ClientChange::Flying(a.flags & 2 != 0));
        }
        Serverbound::PlayerInput(i) => {
            ctx.link.client(me, ClientChange::Sneaking(i.input.shift));
        }
        // The wire ID is one more than the entity's; 0 is a click at nothing.
        Serverbound::SpectatorAction(a) => {
            if let Some(target) = a.entity.0.checked_sub(1).and_then(|id| control.uuid_of(id)) {
                acted(ctx, profile, ClientAction::Spectate(target));
            }
        }
        Serverbound::TeleportToEntity(t) => {
            acted(ctx, profile, ClientAction::TeleportToEntity(t.target));
        }
        Serverbound::PlayerCommand(c) => {
            if let Some(change) = client_info::command(c.action) {
                ctx.link.client(me, change);
            }
        }
        p => return other(ctx, profile, control, &p),
    }
    None
}

/// The packets of the recipe book, of attacks and of what a player does with blocks and items.
fn other(
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    packet: &Serverbound,
) -> Option<Refused> {
    let action = control
        .attack(packet)
        .or_else(|| control.use_entity(packet));
    let action = action.or_else(|| recipe_book::action(packet));
    let action = action
        .or_else(|| testing::action(packet))
        .or_else(|| structure_block::action(packet))
        .or_else(|| jigsaw_block::action(packet))
        .or_else(|| sign::action(packet));
    if let Some(action) = action.or_else(|| interact::action(&ctx.components, packet)) {
        return (!acted(ctx, profile, action)).then_some(Refused::Invalid);
    }
    tracing::trace!(packet = packet.name(), "play packet");
    None
}

/// What a client does on a screen: a container, a menu or a dialog.
fn screen(ctx: &EdgeContext, profile: &Profile, control: &mut Control, packet: Serverbound) {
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

/// Tells the kernel where the client says it is. The kernel checks it in worlds
/// with physics ([ADR 0199](../../../../docs/adr/0199-movement-validation-behind-the-movement-event.md)).
/// A plugin can cancel a move ([ADR 0132](../../../../docs/adr/0132-client-events.md)).
fn moved(
    ctx: &EdgeContext,
    profile: &Profile,
    position: Option<[f64; 3]>,
    rotation: Option<[f32; 2]>,
    flags: &MoveFlags,
) -> Option<Refused> {
    let movement = Movement {
        position,
        rotation,
        on_ground: flags.on_ground,
        horizontal_collision: flags.horizontal_collision,
    };
    let taken = acted(ctx, profile, ClientAction::Move(movement));
    (!taken).then_some(Refused::Invalid)
}

/// Queues what the client did, in packet order.
/// `false` when the action has a value that no action may have.
pub(super) fn acted(ctx: &EdgeContext, profile: &Profile, action: ClientAction) -> bool {
    let taken = Acted::new(profile.id, action);
    let valid = taken.is_some();
    if let Some(a) = taken {
        ctx.link.acted(a);
    }
    valid
}
