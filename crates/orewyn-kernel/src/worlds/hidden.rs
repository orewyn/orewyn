//! What plugins ask single viewers to see of others: hidden, shown, outlined or in other gear.

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds};
use crate::kernel::store::EntityId;
use crate::kernel::tracking::rules::Rules;
use crate::model::Equipped;

/// What a viewer sees of an entity, from the most to the least.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sight {
    /// All of it.
    #[default]
    Shown,
    /// Not the entity; a player keeps its tab entry.
    Hidden,
    /// Neither the entity nor its tab entry.
    Unlisted,
}

/// What a plugin names to hide, by handle or by its own number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hide {
    /// A player.
    Player(Handle),
    /// The plugin's NPC with this number in a world.
    Npc(Handle, u32),
    /// The plugin's entity with this number in a world.
    Entity(Handle, u32),
}

/// [`Hide`] with its handles resolved.
#[derive(Debug)]
pub enum HiddenSubject {
    /// A player.
    Player(EntityId),
    /// The plugin's NPC.
    Npc {
        /// Its world.
        world: String,
        /// The plugin's number for it.
        number: u32,
    },
    /// The plugin's entity.
    Entity {
        /// Its world.
        world: String,
        /// The plugin's number for it.
        number: u32,
    },
}

/// What a plugin says a viewer sees of something.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    /// How much of it.
    Sight(Sight),
    /// A glowing outline in this colour, a place in [`crate::model::TEAM_COLORS`], or none.
    Outline(Option<u8>),
    /// Other items in these slots of a player than it has, each or empty; `None` ends all
    /// that the plugin showed of it.
    Gear(Option<Vec<Equipped>>),
}

/// One change of who sees what.
#[derive(Debug)]
pub struct HiddenChange {
    /// Who it is about; `None` is everyone, also those who join later.
    pub viewer: Option<EntityId>,
    /// What is seen or not.
    pub subject: HiddenSubject,
    /// How it is seen.
    pub look: Look,
}

impl Worlds {
    /// Lets plugins read who is hidden from whom.
    pub(crate) fn publish_sight(&self, rules: &Arc<Rules<Sight>>) {
        if let Ok(mut d) = self.dir.write() {
            d.sight = Arc::clone(rules);
        }
    }

    /// Asks to change what one player, or everyone, sees of `what`.
    ///
    /// # Errors
    ///
    /// A handle that is not live, or a player as its own subject.
    pub fn set_look(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        what: Hide,
        look: Look,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let subject = match what {
            Hide::Player(player) => HiddenSubject::Player(self.player(player)?),
            Hide::Npc(w, number) => HiddenSubject::Npc {
                world: self.world_id(w)?,
                number,
            },
            Hide::Entity(w, number) => HiddenSubject::Entity {
                world: self.world_id(w)?,
                number,
            },
        };
        if matches!(subject, HiddenSubject::Player(p) if viewer == Some(p)) {
            return Err(
                "a player cannot be hidden from, outlined for or dressed for itself".to_owned(),
            );
        }
        let change = HiddenChange {
            viewer,
            subject,
            look,
        };
        let plugin = by.plugin.to_owned();
        self.push(by, Op::Hidden { plugin, change })
    }
}
