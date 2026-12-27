//! Which commands tell a client a value that it holds. Every command is named here, so a new
//! one does not compile until it is known whether a full queue may drop it.

use crate::model::time::TimeShown;
use crate::model::{CombatCommand, PlayerCommand};

use super::Held;

/// The held value that a command tells, which is due if the command does not fit. `None` for
/// a command that another path sends again, and for an event or a change that no current
/// value replaces.
pub(super) const fn held_by(command: &PlayerCommand) -> Option<Held> {
    use PlayerCommand as C;
    Some(match command {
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
        C::Combat(combat) => return held_by_combat(combat),
        // The chunk stream and the fake blocks send these again themselves.
        C::ViewCenter { .. }
        | C::Forget(_)
        | C::Chunks(_)
        | C::ChunkChanged(_)
        | C::FakeBlocks(_)
        // The clock tells the time of its world every second.
        | C::Time(TimeShown::World { .. })
        // ponytail: what follows is lost when it does not fit. Events may be; the state among
        // them needs more than a read of its current value: the effects of a player, a death
        // or respawn, what a plugin showed. Upgrade path: a `Held` variant once the kernel
        // can tell it again whole.
        | C::LowDiskSpace
        | C::Statistics(_)
        | C::Effect(_)
        | C::Travel(_)
        | C::Ping(_)
        | C::Payload { .. }
        | C::Respawn(_)
        | C::Revive { .. }
        | C::TickEnd(_)
        | C::Suggestions { .. }
        | C::OpenSignEditor { .. }
        | C::TestStatus { .. }
        | C::Message(_)
        | C::ResourcePack(_)
        | C::Kick(_)
        | C::Disconnect(_)
        | C::Teleport { .. }
        | C::Turn(_)
        | C::MoveVehicle(_)
        | C::Crack { .. }
        | C::Blocks(_)
        | C::BlockAck(_)
        | C::ActionBar(_)
        | C::Title { .. }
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
        | C::Sound(..)
        | C::StopSound { .. }
        | C::Particles(_)
        | C::Particle { .. }
        | C::SystemMessage { .. }
        | C::OpenBook(_) => return None,
    })
}

const fn held_by_combat(command: &CombatCommand) -> Option<Held> {
    use CombatCommand as C;
    Some(match command {
        C::Health { .. } => Held::Vitals,
        C::LastDeath(_) => Held::LastDeath,
        C::Air(_) => Held::Air,
        C::Frozen(_) => Held::Frozen,
        C::Effects(_)
        | C::Consumed
        | C::Totem(_)
        | C::Velocity(_)
        | C::Explosion { .. }
        | C::Impulse(_)
        | C::Hurt { .. }
        | C::Died { .. }
        | C::Announce(_) => return None,
    })
}
