//! `give` and `clear`.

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
    for player in who(st, by, i) {
        let mut left = count;
        while left > 0 {
            let take = u8::try_from(left).unwrap_or(u8::MAX).min(kind.max_stack);
            let Some(stack) = ItemStack::new(&kind, take) else {
                break;
            };
            st.store_or_drop(player, stack);
            left -= u32::from(take);
        }
        st.show_window(player);
        let to = st.player_name(player);
        st.success(by, &format!("Gave {count} {} to {to}", kind.name));
    }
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
    for player in who(st, by, i) {
        let name = st.player_name(player);
        // As in vanilla, a count of 0 only asks how many there are.
        if most == 0 {
            match st.count_items(player, item) {
                0 => st.reply(by, &format!("No items were found on player {name}")),
                found => st.success(
                    by,
                    &format!("Found {found} matching item(s) on player {name}"),
                ),
            }
        } else {
            let taken = st.take_items(player, item, most);
            st.show_window(player);
            st.success(by, &format!("Removed {taken} item(s) from player {name}"));
        }
    }
}
