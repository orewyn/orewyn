//! The scope that a plugin copy runs at.

use alloc::string::String;

use crate::handles::WorldHandle;
use crate::world::orewyn::plugin::types as t;

/// What a copy learns when it starts: its scope and the key of its world or
/// region. A copy that starts after a trap, a reload or a scope change gets
/// it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// One copy for the instance.
    Instance,
    /// The copy of one world.
    World {
        /// The world's name.
        name: String,
        /// The world's handle.
        handle: WorldHandle,
    },
    /// The copy of one region of a world.
    Region {
        /// The world's name.
        world: String,
        /// The world's handle.
        handle: WorldHandle,
        /// The region's key.
        key: u64,
    },
}

impl Scope {
    /// The scope that the host reports.
    #[must_use]
    pub(crate) fn from_wit(c: t::ScopeContext) -> Self {
        let handle = WorldHandle::from_wit(c.world_handle);
        match c.scope.as_str() {
            "world" => Self::World {
                name: c.world_name,
                handle,
            },
            "region" => Self::Region {
                world: c.world_name,
                handle,
                key: c.region_key,
            },
            _ => Self::Instance,
        }
    }

    /// The name of the world of this copy, if it has one.
    #[must_use]
    pub fn world(&self) -> Option<&str> {
        match self {
            Self::Instance => None,
            Self::World { name, .. } => Some(name),
            Self::Region { world, .. } => Some(world),
        }
    }

    /// The handle of the world of this copy, if it has one.
    #[must_use]
    pub const fn world_handle(&self) -> Option<WorldHandle> {
        match self {
            Self::Instance => None,
            Self::World { handle, .. } | Self::Region { handle, .. } => Some(*handle),
        }
    }

    /// The key of the region of this copy, 0 at the other scopes.
    #[must_use]
    pub const fn region_key(&self) -> u64 {
        match self {
            Self::Region { key, .. } => *key,
            _ => 0,
        }
    }

    /// A key for state that belongs to this copy: the world name, or the
    /// world name and region key, empty at instance scope.
    #[must_use]
    pub fn state_key(&self) -> String {
        match self {
            Self::Instance => String::new(),
            Self::World { name, .. } => name.clone(),
            Self::Region { world, key, .. } => alloc::format!("{world}#{key}"),
        }
    }
}
