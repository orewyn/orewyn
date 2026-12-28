//! What a player's body does.

/// What a player's body does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent bits of the client's state"
)]
pub struct Stance {
    /// Holds the sneak key.
    pub sneaking: bool,
    /// Sprints.
    pub sprinting: bool,
    /// Sprints in water.
    pub swimming: bool,
    /// Glides with an elytra.
    pub gliding: bool,
    /// Eats, drinks, draws a bow, crossbow or trident, or blocks with a shield.
    pub using_item: bool,
}

#[cfg(orewyn_worlds)]
impl crate::Ctx {
    /// What a player's body does, as of the start of this tick. You can call it in decide.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn stance(&self, player: crate::handles::PlayerHandle) -> Result<Stance, crate::Error> {
        let s = crate::world::host::clients::read::stance(player.to_wit())?;
        Ok(Stance {
            sneaking: s.sneaking,
            sprinting: s.sprinting,
            swimming: s.swimming,
            gliding: s.gliding,
            using_item: s.using_item,
        })
    }

    /// Which way a player looks, as of the start of this tick. You can call it in decide.
    ///
    /// The yaw is what the client says, so it can be below 0 or above 360.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn rotation(
        &self,
        player: crate::handles::PlayerHandle,
    ) -> Result<crate::Rotation, crate::Error> {
        let (yaw, pitch) = crate::world::host::clients::read::rotation(player.to_wit())?;
        Ok(crate::Rotation::new(yaw, pitch))
    }
}
