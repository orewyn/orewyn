//! What a client did, from the kernel's types to the bindings. A new client
//! event adds one arm here.

use crate::kernel::events::wire::{
    BlockChange, ClientEvent, CommandCall, CommandValue, DamageCall, PortalKind, PortalTravel,
};
use crate::model::item::ClickMode;
use crate::model::{ClientAction, DialogAnswer, DialogValue, DigStage, Face, Hand};

use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;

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

fn block([x, y, z]: [i32; 3]) -> pe::BlockPosition {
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
        ClientAction::Pong(id) => pe::ClientAction::Pong(*id),
        ClientAction::Swing => pe::ClientAction::Swing,
        ClientAction::Dig(dig) => pe::ClientAction::Dig(pe::Dig {
            stage: match dig.stage {
                DigStage::Start => pe::DigStage::Start,
                DigStage::Abort => pe::DigStage::Abort,
                DigStage::Finish => pe::DigStage::Finish,
            },
            block: block(dig.block),
            face: face(dig.face),
        }),
        ClientAction::UseOnBlock(on) => pe::ClientAction::UseOnBlock(pe::UseOnBlock {
            hand: hand(on.hand),
            block: block(on.block),
            face: face(on.face),
            cursor: {
                let [x, y, z] = on.cursor.map(f64::from);
                pe::Position { x, y, z }
            },
            inside: on.inside,
        }),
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
        ClientAction::ContainerClick(c) => pe::ClientAction::ContainerClick(pe::ContainerClick {
            window: c.window,
            block: c.block.map(block),
            slot: c.slot,
            button: c.button,
            mode: click_mode(c.mode),
        }),
        ClientAction::ContainerOpen(_)
        | ClientAction::PlaceRecipe(_)
        | ClientAction::ContainerCraft(_)
        | ClientAction::ContainerDrag(_)
        | ClientAction::ContainerClose(_) => screen(action),
        ClientAction::MenuClosed(m) => pe::ClientAction::MenuClosed(pe::MenuClosed {
            plugin: m.plugin.clone(),
            menu: m.number,
        }),
        ClientAction::Chat(message) => pe::ClientAction::Chat(message.clone()),
        ClientAction::Command(line) => command(line, None),
        // Not events: the kernel never raises them.
        ClientAction::Confirmed(_)
        | ClientAction::RequestStatistics
        | ClientAction::Suggest { .. }
        | ClientAction::CreativeSlot { .. }
        | ClientAction::ContainerClosed(_)
        | ClientAction::ContainerButton { .. }
        | ClientAction::BookSettings { .. }
        | ClientAction::RecipeSeen(_)
        | ClientAction::SwapHands
        | ClientAction::Drop { .. }
        | ClientAction::PickBlock { .. }
        // `client_to_wit` names the target of an attack; a release raises no event.
        | ClientAction::Attack { .. }
        | ClientAction::ReleaseItem => pe::ClientAction::Pong(0),
    }
}

fn dialog_answer(a: &DialogAnswer) -> pe::DialogAnswer {
    let value = |v: &DialogValue| match v {
        DialogValue::Text(t) => pe::DialogValue::Text(t.clone()),
        DialogValue::Flag(b) => pe::DialogValue::Flag(*b),
        DialogValue::Number(n) => pe::DialogValue::Number(*n),
    };
    pe::DialogAnswer {
        plugin: a.dialog.plugin.clone(),
        dialog: a.dialog.number,
        button: a.button,
        values: a
            .values
            .iter()
            .map(|(k, v)| (k.clone(), value(v)))
            .collect(),
    }
}

/// The events that the kernel raises for container screens.
fn screen(action: &ClientAction) -> pe::ClientAction {
    match action {
        ClientAction::ContainerOpen(at) => pe::ClientAction::ContainerOpen(block(*at)),
        // A click in the recipe book is a click that fills the first input slot.
        ClientAction::PlaceRecipe(p) => pe::ClientAction::ContainerClick(pe::ContainerClick {
            window: p.window,
            block: p.block.map(block),
            slot: p.slot,
            button: 0,
            mode: click_mode(ClickMode::Pickup),
        }),
        ClientAction::ContainerCraft(c) => pe::ClientAction::ContainerCraft(pe::ContainerCraft {
            window: c.click.window,
            block: c.click.block.map(block),
            item: c.item.clone(),
            count: c.count,
            all: c.click.mode == ClickMode::QuickMove,
        }),
        ClientAction::ContainerDrag(d) => pe::ClientAction::ContainerDrag(pe::ContainerDrag {
            window: d.click.window,
            block: d.click.block.map(block),
            slots: d.slots.clone(),
        }),
        ClientAction::ContainerClose(c) => pe::ClientAction::ContainerClose(pe::OpenedContainer {
            window: c.window,
            block: block(c.block),
        }),
        // The caller passes only the four above.
        _ => pe::ClientAction::Pong(0),
    }
}

fn command(line: &str, call: Option<&CommandCall>) -> pe::ClientAction {
    pe::ClientAction::Command(pe::CommandEvent {
        line: line.to_owned(),
        call: call.map(|c| pe::CommandCall {
            pattern: c.pattern.clone(),
            args: c.args.iter().map(command_value).collect(),
        }),
    })
}

fn command_value(value: &CommandValue) -> pe::CommandValue {
    match value {
        CommandValue::Text(t) => pe::CommandValue::Text(t.clone()),
        CommandValue::Int(i) => pe::CommandValue::Int(*i),
        CommandValue::Bool(b) => pe::CommandValue::Flag(*b),
        CommandValue::Players(p) => {
            pe::CommandValue::Players(p.iter().map(|h| handle_to_wit(*h)).collect())
        }
        CommandValue::Position([x, y, z]) => pe::CommandValue::Position((*x, *y, *z)),
    }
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

pub(super) fn damage_to_wit(call: &DamageCall) -> pe::DamageRequest {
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
        action: match &c.action {
            ClientAction::Command(line) => command(line, c.command.as_ref()),
            // The kernel raises an attack only at a player that it can name.
            ClientAction::Attack { .. } => c.target.map_or(pe::ClientAction::Swing, |t| {
                pe::ClientAction::Attack(handle_to_wit(t))
            }),
            other => action(other),
        },
    }
}
