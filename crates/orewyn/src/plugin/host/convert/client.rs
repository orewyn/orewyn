//! What a client did, from the kernel's types to the bindings. A new client
//! event adds one arm here.

mod answers;
mod command;
mod health;
mod screen;
mod target;

use answers::{custom_click, dialog_answer, menu_closed, menu_text, message_click, sign_answer};
pub(super) use command::console_to_wit;
use command::{command, suggest};
use health::connection;
use screen::screen;
use target::target_to_wit;

use super::entity_to_wit;
use super::events::handle_to_wit;
use crate::kernel::events::wire::{
    BlockChange, ClientEvent, DamageCall, LightningCall, LightningCause, PortalKind, PortalTravel,
};
use crate::model::item::ClickMode;
use crate::model::{ClientAction, Dig, DigStage, Face, Hand, UseOnBlock};
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

fn hand(h: Hand) -> pe::Hand {
    match h {
        Hand::Main => pe::Hand::Main,
        Hand::Off => pe::Hand::Off,
    }
}

fn face(f: Face) -> pe::BlockFace {
    match f {
        Face::Down => pe::BlockFace::Down,
        Face::Up => pe::BlockFace::Up,
        Face::North => pe::BlockFace::North,
        Face::South => pe::BlockFace::South,
        Face::West => pe::BlockFace::West,
        Face::East => pe::BlockFace::East,
    }
}

pub(super) fn block([x, y, z]: [i32; 3]) -> pe::BlockPosition {
    pe::BlockPosition { x, y, z }
}

fn rotation([yaw, pitch]: [f32; 2]) -> pe::Rotation {
    pe::Rotation { yaw, pitch }
}

fn click_mode(mode: ClickMode) -> pe::ClickMode {
    match mode {
        ClickMode::Pickup => pe::ClickMode::Pickup,
        ClickMode::QuickMove => pe::ClickMode::QuickMove,
        ClickMode::Swap => pe::ClickMode::Swap,
        ClickMode::Clone => pe::ClickMode::Clone,
        ClickMode::Throw => pe::ClickMode::Throw,
        ClickMode::QuickCraft => pe::ClickMode::QuickCraft,
        ClickMode::PickupAll => pe::ClickMode::PickupAll,
    }
}

fn action(action: &ClientAction) -> pe::ClientAction {
    match action {
        ClientAction::Move(m) => pe::ClientAction::Movement(pe::Movement {
            position: m.position.map(|[x, y, z]| pe::Position { x, y, z }),
            rotation: m.rotation.map(rotation),
            on_ground: m.on_ground,
            horizontal_collision: m.horizontal_collision,
        }),
        ClientAction::VehicleMove(m) => super::ride::vehicle_move(m),
        ClientAction::Pong(id) => pe::ClientAction::Pong(*id),
        ClientAction::Connection(health) => connection(health),
        ClientAction::Swing => pe::ClientAction::Swing,
        ClientAction::SwapHands => pe::ClientAction::SwapHands,
        ClientAction::Dig(d) => dig(d),
        ClientAction::UseOnBlock(on) => use_on_block(on),
        ClientAction::UseItem(used) => pe::ClientAction::UseItem(pe::UseItem {
            hand: hand(used.hand),
            rotation: rotation(used.rotation),
        }),
        ClientAction::HeldSlot(slot) => pe::ClientAction::HeldSlot(*slot),
        ClientAction::Payload(payload) => pe::ClientAction::Payload(pe::Payload {
            channel: payload.channel.clone(),
            data: payload.data.clone(),
        }),
        ClientAction::MenuClick(m) => pe::ClientAction::MenuClick(pe::MenuClick {
            plugin: m.menu.plugin.clone(),
            menu: m.menu.number,
            slot: m.slot,
            button: m.button,
            shift: m.shift,
        }),
        ClientAction::DialogAnswer(a) => pe::ClientAction::DialogAnswer(dialog_answer(a)),
        ClientAction::MessageClick(c) => message_click(c),
        ClientAction::SignAnswer(a) => sign_answer(a),
        ClientAction::ResourcePack(a) => super::pack::resource_pack(a),
        ClientAction::ContainerClick(_)
        | ClientAction::ContainerOpen(_)
        | ClientAction::PlaceRecipe(_)
        | ClientAction::ContainerCraft(_)
        | ClientAction::ContainerDrag(_)
        | ClientAction::ContainerClose(_) => screen(action),
        ClientAction::MenuClosed(m) => menu_closed(m),
        ClientAction::MenuText(t) => menu_text(t),
        ClientAction::Chat(message) => pe::ClientAction::Chat(message.clone()),
        ClientAction::Command(line) => command(line, None, None),
        ClientAction::SignCommand(c) => command(&c.line, None, Some(c.sign)),
        ClientAction::CustomClick(c) => custom_click(c),
        ClientAction::CommandSuggest(s) => suggest(s),
        // Not events, what names a target (`client_to_wit` does) and the release.
        ClientAction::Confirmed(_)
        | ClientAction::RequestStatistics
        | ClientAction::Respawn
        | ClientAction::Suggest { .. }
        | ClientAction::CreativeSlot { .. }
        | ClientAction::ContainerClosed(_)
        | ClientAction::UseEntity { .. }
        | ClientAction::ContainerButton { .. }
        | ClientAction::AnvilName(_)
        | ClientAction::SetBeacon { .. }
        | ClientAction::SelectTrade(_)
        | ClientAction::SetTestBlock { .. }
        | ClientAction::TestInstance { .. }
        | ClientAction::SetStructureBlock(_)
        | ClientAction::SignText(_)
        | ClientAction::EditBook { .. }
        | ClientAction::Jigsaw(_)
        | ClientAction::ContainerSlotState { .. }
        | ClientAction::BookSettings { .. }
        | ClientAction::RecipeSeen(_)
        | ClientAction::Drop { .. }
        | ClientAction::Spectate(_)
        | ClientAction::TeleportToEntity(_)
        | ClientAction::PickBlock { .. }
        | ClientAction::Attack { .. }
        | ClientAction::ReleaseItem
        | ClientAction::Stab => pe::ClientAction::Pong(0),
    }
}

fn use_on_block(on: &UseOnBlock) -> pe::ClientAction {
    let [x, y, z] = on.cursor.map(f64::from);
    pe::ClientAction::UseOnBlock(pe::UseOnBlock {
        hand: hand(on.hand),
        block: block(on.block),
        face: face(on.face),
        cursor: pe::Position { x, y, z },
        inside: on.inside,
    })
}

fn dig(dig: &Dig) -> pe::ClientAction {
    pe::ClientAction::Dig(pe::Dig {
        stage: match dig.stage {
            DigStage::Start => pe::DigStage::Start,
            DigStage::Abort => pe::DigStage::Abort,
            DigStage::Finish => pe::DigStage::Finish,
        },
        block: block(dig.block),
        face: face(dig.face),
    })
}

pub(super) fn block_to_wit(change: &BlockChange) -> pe::BlockChange {
    let (to, state) = change.blocks.first().copied().unwrap_or_default();
    pe::BlockChange {
        from: block(change.from),
        to: block(to),
        state,
    }
}

pub(super) fn portal_to_wit(travel: &PortalTravel) -> pe::PortalTravel {
    pe::PortalTravel {
        player: handle_to_wit(travel.player),
        portal: match travel.portal {
            PortalKind::Nether => pe::PortalKind::Nether,
            PortalKind::End => pe::PortalKind::End,
        },
        block: block(travel.block),
        to: travel.to.clone(),
    }
}

pub(super) fn lightning_to_wit(call: &LightningCall) -> pe::LightningStrike {
    pe::LightningStrike {
        position: block(call.position),
        cause: match call.cause {
            LightningCause::Weather => pe::LightningCause::Weather,
            LightningCause::Channeling => pe::LightningCause::Channeling,
            LightningCause::Command => pe::LightningCause::Command,
            LightningCause::Trap => pe::LightningCause::Trap,
        },
    }
}

/// A hit on a player, or on a mob.
pub(super) fn hit_to_wit(call: DamageCall) -> wit::Body {
    let hit = damage_to_wit(&call);
    match call.mob {
        Some(mob) => wit::Body::EntityDamage(wit::EntityDamageRequest {
            entity: entity_to_wit(mob),
            hit,
        }),
        None => wit::Body::Damage(hit),
    }
}

fn damage_to_wit(call: &DamageCall) -> pe::DamageRequest {
    pe::DamageRequest {
        player: handle_to_wit(call.player),
        attacker: call.attacker.map(handle_to_wit),
        kind: call.kind.clone(),
        damage: call.damage,
        armor: call.armor,
        toughness: call.toughness,
        armor_effectiveness: call.armor_effectiveness,
        resistance: call.resistance,
        protection: call.protection,
        absorption: call.absorption,
    }
}

pub(super) fn client_to_wit(c: &ClientEvent) -> pe::ClientEvent {
    pe::ClientEvent {
        player: handle_to_wit(c.player),
        seq: c.seq,
        arrival: c.arrival,
        click: c.click.as_ref().map(|f| pe::ClickFacts {
            item: f.item.clone(),
            block: f.block.clone(),
            point: f.point.map(|[x, y, z]| pe::Position { x, y, z }),
            after_click: f.after_click,
        }),
        action: match &c.action {
            ClientAction::Command(line) => command(line, c.command.as_ref(), None),
            ClientAction::SignCommand(s) => command(&s.line, c.command.as_ref(), Some(s.sign)),
            // What the kernel cannot name, such as an entity that just went, is only a swing.
            ClientAction::Attack { .. } => c.target.as_ref().map_or(pe::ClientAction::Swing, |t| {
                pe::ClientAction::Attack(target_to_wit(t))
            }),
            ClientAction::UseEntity { hand: used, .. } => {
                c.target.as_ref().map_or(pe::ClientAction::Swing, |t| {
                    pe::ClientAction::InteractEntity(pe::EntityUse {
                        target: target_to_wit(t),
                        hand: hand(*used),
                    })
                })
            }
            other => action(other),
        },
    }
}
