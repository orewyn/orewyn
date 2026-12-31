//! What a client did, from the kernel's types to the bindings. A new client
//! event adds one arm here.

mod answers;
mod command;
pub(crate) mod footstep;
mod health;
mod hit;
mod screen;
pub(crate) mod strike;
mod target;

pub(super) use target::{entity_to_wit, target_to_wit};

use answers::{
    answer_refused, custom_click, dialog_answer, menu_closed, menu_text, menu_trade, message_click,
    set_command, sign_answer,
};
pub(super) use command::console_to_wit;
use command::{command, suggest};
use health::connection;
pub(super) use hit::{hit_to_wit, lightning_to_wit};
use screen::screen;

use super::events::handle_to_wit;
use crate::kernel::events::wire::{BlockChange, ClientEvent, PortalKind, PortalTravel};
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

pub(super) fn face(f: Face) -> pe::BlockFace {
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

fn chat(message: &crate::model::ChatMessage) -> pe::ClientAction {
    pe::ClientAction::Chat(pe::ChatMessage {
        text: message.text.clone(),
        signed: message.signed.is_some(),
        id: message.id.to_string(),
    })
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
        ClientAction::SetCommand(set) => set_command(set),
        ClientAction::ResourcePack(a) => super::pack::resource_pack(a),
        ClientAction::ContainerClick(_)
        | ClientAction::ContainerOpen(_)
        | ClientAction::PlaceRecipe(_)
        | ClientAction::ContainerCraft(_)
        | ClientAction::ContainerDrag(_)
        | ClientAction::ContainerClose(_) => screen(action),
        ClientAction::MenuClosed(m) => menu_closed(m),
        ClientAction::AnswerRefused(r) => answer_refused(r),
        ClientAction::MenuText(t) => menu_text(t),
        ClientAction::MenuTrade(t) => menu_trade(t),
        ClientAction::Chat(m) => chat(m),
        ClientAction::Command(c) => command(&c.line, None, None),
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
        | ClientAction::SelectInBundle { .. }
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

pub(super) fn gateway_to_wit(call: crate::kernel::events::wire::GatewayCall) -> wit::GatewayEntry {
    use crate::kernel::events::wire::GatewayTraveller as From;
    wit::GatewayEntry {
        gateway: block(call.gateway),
        traveller: match call.traveller {
            From::Player(p) => wit::GatewayTraveller::Player(handle_to_wit(p)),
            From::Entity(e) => wit::GatewayTraveller::Entity(super::entity_to_wit(e)),
            From::EnderPearl(p) => wit::GatewayTraveller::EnderPearl(p.map(handle_to_wit)),
        },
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
            ClientAction::Command(c2) => command(&c2.line, c.command.as_deref(), None),
            ClientAction::SignCommand(s) => command(&s.line, c.command.as_deref(), Some(s.sign)),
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
