//! The calls that play and stop sounds.

use super::{Sound, SoundCategory};
use crate::Vec3;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::world::host::display::write;

/// A volume or pitch as the host takes it. A negative one or one that is no number
/// is 0, and the host refuses one that is too high.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a cast saturates, and the host checks the range"
)]
fn thousandths(v: f32) -> u32 {
    (v * 1000.0) as u32
}

impl Ctx {
    /// Plays `sound` to this player from the place `at`. At most 32 sounds
    /// are played or stopped for one player in one tick.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the name is not a sound name of at most 256
    /// bytes. Also when the volume or pitch is too high, or the tick's limit is used up.
    pub fn play_sound(
        &mut self,
        player: PlayerHandle,
        sound: &Sound,
        at: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(write::sound(
            player.to_wit(),
            &sound.name,
            sound.category.name(),
            x,
            y,
            z,
            thousandths(sound.volume),
            thousandths(sound.pitch),
            sound.seed,
        )?)
    }

    /// Plays `sound` at the place `at` of `world`. Every player near enough hears
    /// it: closer than 16 blocks, or 16 times the volume above 1. A plugin plays at
    /// most 256 sounds a tick this way.
    ///
    /// ```ignore
    /// #[orewyn::block_event]
    /// fn extend(&mut self, ctx: &mut Ctx, level: &mut Level<'_>, at: BlockPos, _: u8, _: u8) {
    ///     let sound = Sound::new("block.piston.extend").category(SoundCategory::Block);
    ///     let centre = [at.x, at.y, at.z].map(|v| f64::from(v) + 0.5);
    ///     let _ = ctx.play_sound_at(level.world(), &sound, centre);
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or the name is not a sound name of at most 256
    /// bytes. Also when the volume or pitch is too high, the place is not finite, or
    /// the tick's limit is used up.
    pub fn play_sound_at(
        &mut self,
        world: WorldHandle,
        sound: &Sound,
        at: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(write::world_sound(
            world.to_wit(),
            &sound.name,
            sound.category.name(),
            x,
            y,
            z,
            thousandths(sound.volume),
            thousandths(sound.pitch),
            sound.seed,
        )?)
    }

    /// As [`Ctx::play_sound_at`], and under its limit, for those near but `player`, whose
    /// client has played the sound already, such as the sound of a use that it predicted.
    /// Nor do those who do not see `player` hear it.
    ///
    /// # Errors
    ///
    /// As for [`Ctx::play_sound_at`], and when the handle of `player` is stale.
    pub fn play_sound_at_except(
        &mut self,
        world: WorldHandle,
        sound: &Sound,
        at: impl Into<Vec3>,
        player: PlayerHandle,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(write::world_sound_except(
            world.to_wit(),
            &sound.name,
            sound.category.name(),
            x,
            y,
            z,
            thousandths(sound.volume),
            thousandths(sound.pitch),
            sound.seed,
            player.to_wit(),
        )?)
    }

    /// Plays `sound` to this player from `source`, a player whom it follows.
    ///
    /// # Errors
    ///
    /// As for [`Ctx::play_sound`].
    pub fn play_sound_from(
        &mut self,
        player: PlayerHandle,
        source: PlayerHandle,
        sound: &Sound,
    ) -> Result<(), Error> {
        Ok(write::player_sound(
            player.to_wit(),
            source.to_wit(),
            &sound.name,
            sound.category.name(),
            thousandths(sound.volume),
            thousandths(sound.pitch),
            sound.seed,
        )?)
    }

    /// Plays `sound` to this player from this plugin's NPC with number `npc`
    /// in the player's world. Plays nothing when the player sees no such NPC.
    ///
    /// # Errors
    ///
    /// As for [`Ctx::play_sound`].
    pub fn play_sound_from_npc(
        &mut self,
        player: PlayerHandle,
        npc: u32,
        sound: &Sound,
    ) -> Result<(), Error> {
        Ok(write::npc_sound(
            player.to_wit(),
            npc,
            &sound.name,
            sound.category.name(),
            thousandths(sound.volume),
            thousandths(sound.pitch),
            sound.seed,
        )?)
    }

    /// Stops this player's sounds with this name and category. `None` means
    /// every one.
    ///
    /// # Errors
    ///
    /// As for [`Ctx::play_sound`].
    pub fn stop_sound(
        &mut self,
        player: PlayerHandle,
        name: Option<&str>,
        category: Option<SoundCategory>,
    ) -> Result<(), Error> {
        Ok(write::stop_sound(
            player.to_wit(),
            name.unwrap_or_default(),
            category.map_or("", SoundCategory::name),
        )?)
    }
}
