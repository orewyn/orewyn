//! What a checked manifest is asked.

use super::Manifest;

impl Manifest {
    /// Whether it claims blocks, weather ticks, minecarts, items or crafting grids, so that it runs once for the instance
    /// and the instance does not start without it.
    #[must_use]
    pub fn claims(&self) -> bool {
        !self.blocks.is_empty()
            || self.weather_ticks
            || self.minecarts
            || !self.items.is_empty()
            || !self.crafting.is_empty()
    }

    /// Whether some event needs the answer of this plugin (`closed = true`).
    #[must_use]
    pub fn has_required_check(&self) -> bool {
        self.events.values().any(|sub| sub.closed)
    }

    /// Whether it declares the permission `name`, also by a regular expression.
    #[must_use]
    pub fn declares_permission(&self, name: &str) -> bool {
        self.named_permissions.contains_key(name)
            || self.permission_patterns.values().any(|p| p.matches(name))
    }

    /// Whether it sets the permissions of players. A player who joins then runs no command
    /// until it has set theirs.
    #[must_use]
    pub fn sets_permissions(&self) -> bool {
        self.permissions.request.contains("host:permissions/write")
    }
}
