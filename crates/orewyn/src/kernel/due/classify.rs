//! What a full queue does to each command. Every command is named here, so a new one does not
//! compile until it is known whether it may be dropped.

use crate::model::time::TimeShown;
use crate::model::{CombatCommand, PlayerCommand};

use super::Held;

/// What becomes of a command that does not fit in a player's queue.
pub(super) enum IfFull {
    /// The kernel can read the value back: it is due, and read again as it is sent.
    Due(Held),
    /// Nothing is kept: another path sends it again, or it is over by the time it would come.
    Drop,
    /// The command itself is kept, and sent in order once the queue has room.
    Keep,
}

pub(super) const fn if_full(command: &PlayerCommand) -> IfFull {
    use PlayerCommand as C;
    IfFull::Due(match command {
        C::SimulationDistance(_) => Held::SimulationDistance,
        C::ViewDistance(_) => Held::ViewDistance,
        C::GameMode(..) => Held::GameMode,
        C::Abilities(_) => Held::Abilities,
        C::OperatorLevel(_) => Held::OperatorLevel,
        C::CommandTree(_) => Held::CommandTree,
        C::ReducedDebugInfo(_) => Held::ReducedDebugInfo,
        C::LimitedCrafting(_) => Held::LimitedCrafting,
        C::Difficulty(_) => Held::Difficulty,
        C::Border(_) => Held::Border,
        C::Weather(_) => Held::Weather,
        C::Time(TimeShown::Ticking { .. }) => Held::Ticking,
        C::Time(TimeShown::Step(_)) => Held::TickStep,
        C::ServerLinks(_) => Held::ServerLinks,
        C::TabList { .. } => Held::TabList,
        C::Vanished(_) => Held::Vanished,
        C::Experience(_) => Held::Experience,
        C::HeldSlot(_) => Held::HotbarSlot,
        C::Window(_) => Held::Window,
        C::Combat(combat) => return if_full_combat(combat),
        // The chunk stream and the fake blocks send these again themselves.
        C::ViewCenter { .. }
        | C::Forget(_)
        | C::Chunks(_)
        | C::ChunkChanged(_)
        | C::FakeBlocks(_)
        // The clock tells the time of its world every second.
        | C::Time(TimeShown::World { .. })
        // What is heard or seen once, and would be wrong later.
        | C::LowDiskSpace
        | C::Effect(_)
        | C::TickEnd(_)
        | C::Message(_)
        | C::SystemMessage { .. }
        | C::ActionBar(_)
        | C::Title { .. }
        | C::Crack { .. }
        | C::Sound(..)
        | C::Particles(_)
        | C::Particle { .. } => return IfFull::Drop,
        C::Statistics(_)
        | C::Travel(_)
        | C::Ping(_)
        | C::Payload { .. }
        | C::Respawn(_)
        | C::Revive { .. }
        | C::Suggestions { .. }
        | C::OpenSignEditor { .. }
        | C::TestStatus { .. }
        | C::ResourcePack(_)
        | C::Kick(_)
        | C::Disconnect(_)
        | C::Teleport { .. }
        | C::Turn(_)
        | C::MoveVehicle(_)
        | C::Blocks(_)
        | C::BlockAck(_)
        | C::ClearTitle
        | C::TitlePart(_)
        | C::BossBar { .. }
        | C::Environment(_)
        | C::RemoveBossBar(_)
        | C::Board(_)
        | C::Outline(..)
        | C::OpenMenu(_)
        | C::CloseMenu(_)
        | C::ShowDialog(_)
        | C::ShowRegistryDialog(_)
        | C::ShowInlineDialog(_)
        | C::CloseDialog(_)
        | C::RecipeBook(_)
        | C::CloseWindow(_)
        | C::Advancements(_)
        | C::Others(_)
        | C::StopSound { .. }
        | C::OpenBook(_) => return IfFull::Keep,
    })
}

const fn if_full_combat(command: &CombatCommand) -> IfFull {
    use CombatCommand as C;
    IfFull::Due(match command {
        C::Health { .. } => Held::Vitals,
        C::LastDeath(_) => Held::LastDeath,
        C::Air(_) => Held::Air,
        C::Frozen(_) => Held::Frozen,
        // A push or a flash that comes late is worse than none.
        C::Velocity(_)
        | C::Explosion { .. }
        | C::Impulse(_)
        | C::Hurt { .. }
        | C::Totem(_)
        | C::Announce(_) => return IfFull::Drop,
        C::Effects(_) | C::Consumed | C::Died { .. } => return IfFull::Keep,
    })
}
