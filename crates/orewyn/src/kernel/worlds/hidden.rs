//! What plugins ask to hide and to show again.

use crate::plugin::contracts::Handle;

use super::{Op, Sender, Worlds};
use crate::kernel::store::EntityId;

/// What a viewer sees of an entity, from the most to the least.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sight {
    /// All of it.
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

/// One change of who sees what.
#[derive(Debug)]
pub struct HiddenChange {
    /// Who it is about; `None` is everyone, also those who join later.
    pub viewer: Option<EntityId>,
    /// What is seen or not.
    pub subject: HiddenSubject,
    /// How much of it.
    pub sight: Sight,
}

impl Worlds {
    /// Asks to change what one player, or everyone, sees of `what`.
    ///
    /// # Errors
    ///
    /// A handle that is not live, or a player hidden from itself.
    pub fn set_sight(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        what: Hide,
        sight: Sight,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let world = |w| {
            let found = self.handles.resolve_world(w);
            found.ok_or("not a live world handle")
        };
        let subject = match what {
            Hide::Player(player) => HiddenSubject::Player(self.player(player)?),
            Hide::Npc(w, number) => HiddenSubject::Npc {
                world: world(w)?,
                number,
            },
            Hide::Entity(w, number) => HiddenSubject::Entity {
                world: world(w)?,
                number,
            },
        };
        if matches!(subject, HiddenSubject::Player(p) if viewer == Some(p)) {
            return Err("a player cannot be hidden from itself".to_owned());
        }
        let change = HiddenChange {
            viewer,
            subject,
            sight,
        };
        let plugin = by.plugin.to_owned();
        self.push(by, Op::Hidden { plugin, change })
    }
}
