//! The movement keys that a player holds.

/// The movement keys that a player holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "independent keys")]
// twin type: the SDK names only its own types
pub struct HeldKeys {
    /// Walk ahead.
    pub forward: bool,
    /// Walk back.
    pub backward: bool,
    /// Walk to the left.
    pub left: bool,
    /// Walk to the right.
    pub right: bool,
    /// Jump.
    pub jump: bool,
    /// Sneak.
    pub sneak: bool,
    /// The sprint key, which is not whether the player sprints.
    pub sprint: bool,
}

#[cfg(orewyn_worlds)]
impl crate::Ctx {
    /// The movement keys that a player holds, as their client last said. You can call it in decide.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn held_keys(
        &self,
        player: crate::handles::PlayerHandle,
    ) -> Result<HeldKeys, crate::Error> {
        let k = crate::world::host::clients::read::held_keys(player.to_wit())?;
        Ok(HeldKeys {
            forward: k.forward,
            backward: k.backward,
            left: k.left,
            right: k.right,
            jump: k.jump,
            sneak: k.sneak,
            sprint: k.sprint,
        })
    }
}
