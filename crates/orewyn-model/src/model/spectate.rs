//! Why a spectator stops viewing through an entity.

/// Why a view ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectateEndReason {
    /// The spectator sneaked.
    Sneak,
    /// The spectator was teleported, or moved to another world.
    Teleport,
    /// The spectator left spectator mode.
    GameMode,
    /// The target left the world of the spectator, or is hidden from it now.
    TargetLeft,
    /// A command or a plugin gave the spectator its own view back.
    Stopped,
    /// The spectator views through another target now.
    Switched,
}
