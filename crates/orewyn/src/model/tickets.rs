//! Tickets keep chunks loaded and ticking with no player near them.

use std::fmt::Debug;
use std::io;

use orewyn_shared::world::ChunkPos;

/// The level of a chunk that is loaded and does not tick, as vanilla counts levels: a lower
/// level does more.
const FULL_LEVEL: u8 = 33;

/// What holds a ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TicketKind {
    /// `/forceload`.
    Forced,
    /// A traveller came out of a portal here.
    Portal,
    /// A thrown ender pearl is here, or was a moment ago.
    EnderPearl,
    /// A plugin holds it (`host:worlds/manage`).
    Plugin,
}

impl TicketKind {
    /// The kinds that vanilla saves.
    pub const ALL: [Self; 2] = [Self::Forced, Self::Portal];

    /// The name in `chunk_tickets.dat`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Forced => "minecraft:forced",
            Self::Portal => "minecraft:portal",
            Self::EnderPearl => "minecraft:ender_pearl",
            // Never saved.
            Self::Plugin => "orewyn:plugin",
        }
    }

    /// Vanilla's ticket level of the chunk that holds it.
    #[must_use]
    pub const fn level(self) -> u8 {
        match self {
            Self::Forced | Self::EnderPearl | Self::Plugin => 31,
            Self::Portal => 30,
        }
    }

    /// The ticks after which it goes, if it does.
    #[must_use]
    pub const fn timeout(self) -> Option<u64> {
        match self {
            Self::Forced | Self::Plugin => None,
            Self::Portal => Some(300),
            Self::EnderPearl => Some(40),
        }
    }

    /// Whether it is kept in the save.
    #[must_use]
    pub fn saved(self) -> bool {
        Self::ALL.contains(&self)
    }

    /// How many chunks around stay loaded.
    #[must_use]
    pub const fn loaded_radius(self) -> u8 {
        FULL_LEVEL - self.level()
    }

    /// How many chunks around run scheduled ticks (vanilla's block ticking).
    #[must_use]
    pub const fn block_radius(self) -> u8 {
        self.loaded_radius() - 1
    }

    /// How many chunks around also get random ticks (vanilla's entity ticking).
    #[must_use]
    pub const fn random_radius(self) -> u8 {
        self.loaded_radius() - 2
    }
}

/// One saved ticket.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ticket {
    /// What holds it.
    pub kind: TicketKind,
    /// The chunk that it is for.
    pub chunk: ChunkPos,
    /// The ticks until it goes; 0 for a kind with no timeout.
    pub ticks_left: u64,
}

/// The file that keeps the tickets of a dimension.
pub trait SavedTickets: Debug + Send + Sync {
    /// The saved tickets.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn read(&self) -> io::Result<Vec<Ticket>>;

    /// Keeps the tickets. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be read or written.
    fn write(&self, tickets: &[Ticket]) -> io::Result<()>;
}
