//! The words that Tab suggests in a player's chat, such as emotes, channel
//! names or mentions. Each plugin has its own words at each player.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn emotes(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     ctx.set_chat_words(player, &[":wave:", ":shrug:"])?;
//!     ctx.add_chat_words(player, &["#trade"])?;
//!     ctx.remove_chat_words(player, &[":shrug:"])
//! }
//! # let _ = emotes;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    /// One word a line. A line break in a word becomes a space, which the host refuses.
    fn lines(words: &[&str]) -> String {
        let one = |word: &&str| word.replace(['\n', '\r'], " ") + "\n";
        words.iter().map(one).collect()
    }

    impl Ctx {
        /// Adds words that Tab suggests in a player's chat. A word is 1 to 64
        /// characters without spaces, and a plugin has at most 1024 at a player.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a word or the number of words is over a
        /// limit, or the permission is missing. No word is added then.
        pub fn add_chat_words(
            &mut self,
            player: PlayerHandle,
            words: &[&str],
        ) -> Result<(), Error> {
            Ok(write::add_chat_words(player.to_wit(), &lines(words))?)
        }

        /// Takes words of this plugin away from a player.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a word is not valid or the permission is
        /// missing.
        pub fn remove_chat_words(
            &mut self,
            player: PlayerHandle,
            words: &[&str],
        ) -> Result<(), Error> {
            Ok(write::remove_chat_words(player.to_wit(), &lines(words))?)
        }

        /// Puts words in place of all of this plugin's words of a player. No
        /// words takes them away.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a word or the number of words is over a
        /// limit, or the permission is missing. Nothing changes then.
        pub fn set_chat_words(
            &mut self,
            player: PlayerHandle,
            words: &[&str],
        ) -> Result<(), Error> {
            Ok(write::set_chat_words(player.to_wit(), &lines(words))?)
        }
    }
}
