//! The name that a player types at an anvil.

use crate::kernel::events::wire::PlayerAct;
use crate::kernel::inventory::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::Intent;

const RENAME: &str = "orewyn:player/rename-item";
/// The longest name, as vanilla counts it.
const MAX_NAME: usize = 50;

impl State {
    /// The player typed in the name field of an anvil. A watched name counts only when the
    /// plugins have answered, and one question at a time is open: the last name counts.
    pub(crate) fn name_anvil_item(&mut self, player: EntityId, name: &str) {
        let watched = self.watched(RENAME);
        let inventory = self.inventory(player);
        let at_anvil = inventory
            .open
            .as_ref()
            .is_some_and(|o| o.kind == Kind::Anvil);
        if !at_anvil || name.chars().count() > MAX_NAME || inventory.anvil.typed == name {
            return;
        }
        name.clone_into(&mut inventory.anvil.typed);
        inventory.anvil.waits = watched;
        if !watched {
            name.clone_into(&mut inventory.anvil.name);
        } else if !self.acts.waits(player, RENAME) {
            self.ask_name(player, name.to_owned());
        }
        self.show_window(player);
    }

    fn ask_name(&mut self, player: EntityId, name: String) {
        let Some(open) = &self.inventory(player).open else {
            return;
        };
        let (block, window) = (open.used, open.window);
        let act = PlayerAct::RenameItem { block, name };
        self.acts.hold(player, act, Intent::Rename(window));
    }

    /// The answer about `asked`, typed in the screen `window`: the name that the plugins
    /// allow, or none. A later name, or another screen, is asked about in turn.
    pub(super) fn settle_name(
        &mut self,
        player: EntityId,
        (window, asked): (i32, &str),
        allowed: Option<String>,
    ) -> Result<(), &'static str> {
        // Who left has no inventory any more, and a closed screen waits for nothing.
        let Some(inventory) = self.inventories.players.get_mut(&player) else {
            return Ok(());
        };
        if !inventory.anvil.waits {
            return Ok(());
        }
        let same = inventory.open.as_ref().is_some_and(|o| o.window == window);
        if !same || inventory.anvil.typed != asked {
            let latest = inventory.anvil.typed.clone();
            self.ask_name(player, latest);
            return Ok(());
        }
        inventory.anvil.waits = false;
        let too_long = allowed
            .as_ref()
            .is_some_and(|n| n.chars().count() > MAX_NAME);
        if let Some(name) = allowed.filter(|_| !too_long) {
            inventory.anvil.name = name;
        }
        self.show_window(player);
        if too_long {
            return Err("an anvil name has at most 50 characters");
        }
        Ok(())
    }
}
