//! The events of what a player does on a plugin's menu, dialog or message.

use crate::model::{
    AnswerRefused, CommandBlockMode, CommandHolder, CommandSet, CustomClick, DialogAnswer,
    DialogValue, MenuId, MenuText, MenuTrade, MessageClick, RefusedScreen, SignAnswer,
};

use crate::plugin::host::bindings::orewyn::player::events as pe;

pub(super) fn answer_refused(r: &AnswerRefused) -> pe::ClientAction {
    pe::ClientAction::AnswerRefused(pe::AnswerRefused {
        plugin: r.plugin.clone(),
        screen: match r.screen {
            RefusedScreen::Menu(n) => pe::RefusedScreen::Menu(n),
            RefusedScreen::Dialog(n) => pe::RefusedScreen::Dialog(n),
            RefusedScreen::Sign(n) => pe::RefusedScreen::Sign(n),
        },
    })
}

pub(super) fn menu_closed(m: &MenuId) -> pe::ClientAction {
    pe::ClientAction::MenuClosed(pe::MenuClosed {
        plugin: m.plugin.clone(),
        menu: m.number,
    })
}

pub(super) fn menu_trade(t: &MenuTrade) -> pe::ClientAction {
    pe::ClientAction::MenuTrade(pe::MenuTrade {
        plugin: t.menu.plugin.clone(),
        menu: t.menu.number,
        offer: t.offer,
        times: t.times,
    })
}

pub(super) fn menu_text(t: &MenuText) -> pe::ClientAction {
    pe::ClientAction::MenuText(pe::MenuText {
        plugin: t.menu.plugin.clone(),
        menu: t.menu.number,
        text: t.text.clone(),
    })
}

pub(super) fn custom_click(c: &CustomClick) -> pe::ClientAction {
    pe::ClientAction::CustomClick(pe::CustomClick {
        id: c.id.clone(),
        payload: c.payload.clone(),
        sign: c.sign.map(super::block),
    })
}

pub(super) fn message_click(c: &MessageClick) -> pe::ClientAction {
    pe::ClientAction::MessageClick(pe::MessageClick {
        plugin: c.plugin.clone(),
        id: c.id,
        data: c.data.clone(),
    })
}

pub(super) fn sign_answer(a: &SignAnswer) -> pe::ClientAction {
    pe::ClientAction::SignAnswer(pe::SignAnswer {
        plugin: a.plugin.clone(),
        editor: a.editor,
        lines: a.lines.to_vec(),
    })
}

pub(super) fn dialog_answer(a: &DialogAnswer) -> pe::DialogAnswer {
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

pub(super) fn set_command(set: &CommandSet) -> pe::ClientAction {
    let holder = match set.holder {
        CommandHolder::Block {
            pos: [x, y, z],
            mode,
            conditional,
            always_active,
        } => pe::CommandHolder::Block(pe::CommandBlock {
            position: pe::BlockPosition { x, y, z },
            mode: match mode {
                CommandBlockMode::Chain => pe::CommandBlockMode::Chain,
                CommandBlockMode::Repeating => pe::CommandBlockMode::Repeating,
                CommandBlockMode::Impulse => pe::CommandBlockMode::Impulse,
            },
            conditional,
            always_active,
        }),
        CommandHolder::Cart { uuid, .. } => pe::CommandHolder::Cart(uuid.to_string()),
    };
    pe::ClientAction::SetCommand(pe::CommandSet {
        holder,
        world: set.world.clone(),
        command: set.command.clone(),
        track_output: set.track_output,
    })
}
