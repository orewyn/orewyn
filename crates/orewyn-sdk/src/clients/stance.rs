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

#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "used by the world calls")
)]
impl Stance {
    pub(crate) fn from_text(text: &str) -> Self {
        let on = |key: &str| {
            text.lines()
                .any(|l| l.split_once('=') == Some((key, "true")))
        };
        Self {
            sneaking: on("sneaking"),
            sprinting: on("sprinting"),
            swimming: on("swimming"),
            gliding: on("gliding"),
            using_item: on("using-item"),
        }
    }
}

#[cfg(orewyn_worlds)]
impl crate::Ctx {
    /// What a player's body does, as of the start of this tick. May run in decide.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn stance(&self, player: crate::handles::PlayerHandle) -> Result<Stance, crate::Error> {
        let text = crate::world::host::clients::read::stance(player.to_wit())?;
        Ok(Stance::from_text(&text))
    }
}

#[cfg(test)]
mod tests {
    use super::Stance;

    #[test]
    fn the_text_of_the_host_reads_as_a_stance() {
        let stance =
            Stance::from_text("sneaking=false\nsprinting=true\nswimming=false\ngliding=true");
        assert_eq!(
            stance,
            Stance {
                sprinting: true,
                gliding: true,
                ..Stance::default()
            }
        );
        assert_eq!(Stance::from_text(""), Stance::default());
    }
}
