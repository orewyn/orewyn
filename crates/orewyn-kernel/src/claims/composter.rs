//! The composter of a claim call. Taking its bone meal applies at once. An item that goes in
//! is composted after the call, where the provider of the composter can be asked.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::level::Level;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::composter_slot::{self, Asked};
use crate::model::item::ItemStack;

impl Level {
    pub(super) fn set_composter(
        &mut self,
        pos: Pos,
        level: u8,
        writes: &[(u8, Option<ItemStack>)],
    ) -> Result<(), String> {
        let Some((_, stack)) = writes.iter().find(|w| w.0 == 0) else {
            return Ok(());
        };
        let items = self.items()?;
        match composter_slot::asked(&items, level, stack.as_ref())? {
            Asked::Nothing => {}
            Asked::Take => {
                let state = self.chunks.registry().and_then(composter_slot::emptied);
                if let Some(state) = state {
                    Editor::new(&mut self.chunks, &mut self.changed).set(pos, state, true);
                }
            }
            Asked::Feed(stack) => {
                if self
                    .chunks
                    .state(pos)
                    .and_then(|s| self.chunks.behaviour(s))
                    .is_none()
                {
                    return Err("nothing composts in this composter".to_owned());
                }
                if self.stock.fed.contains_key(&pos) {
                    return Err("a composter takes one item in a call".to_owned());
                }
                self.stock.fed.insert(pos, stack);
            }
        }
        Ok(())
    }
}
