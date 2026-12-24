//! The counters of a block that was broken and the tool that broke it.

use orewyn_shared::world::behaviour::BlockView as _;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::statistics::StatType;

impl State {
    pub(crate) fn block_name_at(&self, player: EntityId, pos: [i32; 3]) -> Option<String> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let name = chunks.registry()?.block_name(chunks.state(pos)?)?;
        Some(name.to_owned())
    }

    /// A block broken in survival: mined if it dropped, and a use of the tool,
    /// which is read before it wears.
    pub(crate) fn count_mining(&mut self, player: EntityId, block: Option<&str>, harvests: bool) {
        if let Some(block) = block.filter(|_| harvests) {
            self.count(player, StatType::Mined, block, 1);
        }
        let held = self.inventory(player).held();
        let tool = held.filter(|h| h.kind.tool.is_some());
        if let Some(tool) = tool.map(|h| h.kind.name.clone()) {
            self.count(player, StatType::Used, &tool, 1);
        }
    }

    pub(crate) fn count_broken(&mut self, player: EntityId, broke: Option<String>) {
        if let Some(item) = broke {
            self.count(player, StatType::Broken, &item, 1);
        }
    }
}
