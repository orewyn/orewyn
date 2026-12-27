//! `give` and `clear`.

use crate::kernel::item_flow::Cause;
use crate::model::command::Invocation;
use crate::model::item::ItemStack;

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The players named by `targets`, or the sender.
fn who(st: &mut State, by: &Source, i: &Invocation) -> Vec<EntityId> {
    if let Some(word) = i.args.get("targets") {
        return st.targets(by, word);
    }
    if let Some(player) = by.executor.filter(|e| st.players.values().any(|p| p == e)) {
        return vec![player];
    }
    st.reply(by, "A player is required to run this command here");
    Vec::new()
}

pub(super) fn give(st: &mut State, by: &Source, i: &Invocation) {
    let name = i.arg("item");
    let Some(kind) = st
        .inventories
        .data
        .table
        .get(name)
        .map(std::sync::Arc::clone)
    else {
        return st.reply(by, &format!("Unknown item '{name}'"));
    };
    let count = i.arg("count").parse::<u32>().unwrap_or(1);
    let players = who(st, by, i);
    for &player in &players {
        let mut left = count;
        while left > 0 {
            let take = u8::try_from(left).unwrap_or(u8::MAX).min(kind.max_stack);
            let Some(stack) = ItemStack::new(&kind, take) else {
                break;
            };
            st.player_flow(player, Some(&kind.name), Cause::Command);
            st.command_made(&stack);
            // What does not fit is dropped, and is as new.
            st.making(Cause::Command, |st| st.store_or_drop(player, stack));
            left -= u32::from(take);
        }
        st.show_window(player);
    }
    let to = match players[..] {
        [] => return,
        [player] => st.player_name(player),
        _ => format!("{} players", players.len()),
    };
    st.success(by, &format!("Gave {count} {} to {to}", kind.name));
}

pub(super) fn clear(st: &mut State, by: &Source, i: &Invocation) {
    let item = match i.args.get("item") {
        Some(name) => match st.inventories.data.table.get(name) {
            Some(kind) => Some(kind.id),
            None => return st.reply(by, &format!("Unknown item '{name}'")),
        },
        None => None,
    };
    let most = i.arg("count").parse::<u32>().unwrap_or(u32::MAX);
    let players = who(st, by, i);
    let Some(&first) = players.first() else {
        return;
    };
    let whom = match players.len() {
        1 => format!("player {}", st.player_name(first)),
        n => format!("{n} players"),
    };
    // As in vanilla, a count of 0 only asks how many there are.
    let mut total: u64 = 0;
    for player in players {
        total += u64::from(if most == 0 {
            st.count_items(player, item)
        } else {
            st.player_flow(player, None, Cause::Command);
            let taken = st.take_items(player, item, most);
            st.show_window(player);
            taken
        });
    }
    st.result(total);
    if total == 0 {
        st.reply(by, &format!("No items were found on {whom}"));
    } else if most == 0 {
        st.success(by, &format!("Found {total} matching item(s) on {whom}"));
    } else {
        st.success(by, &format!("Removed {total} item(s) from {whom}"));
    }
}
