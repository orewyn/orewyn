//! The links of the pause menu. A label of `join.server-links` that the
//! client translates, such as `website`, is shown in the player's language.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn links(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     ctx.server_links(player, &[("website", "https://example.com")])?;
//!     ctx.server_links_for_everyone(&[("Vote", "https://example.com/vote")])
//! }
//! # let _ = links;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::String;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    /// One link a line: the URL, a space and the label.
    fn lines(links: &[(&str, &str)]) -> String {
        let mut out = String::new();
        for (label, url) in links {
            out.push_str(url);
            out.push(' ');
            // A line break would start another link.
            out.extend(label.chars().filter(|c| !c.is_control()));
            out.push('\n');
        }
        out
    }

    impl Ctx {
        /// Sets the links of a player's pause menu, as label and `http` or
        /// `https` URL, in place of those of the config. No links shows none.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a link is not valid or the permission is
        /// missing.
        pub fn server_links(
            &mut self,
            player: PlayerHandle,
            links: &[(&str, &str)],
        ) -> Result<(), Error> {
            Ok(write::server_links(player.to_wit(), &lines(links))?)
        }

        /// Takes this plugin's links of a player away.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn clear_server_links(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear_server_links(player.to_wit())?)
        }

        /// Sets the links of everyone, also of players who join later. A
        /// player's own links win over these.
        ///
        /// # Errors
        ///
        /// When a link is not valid or the permission is missing.
        pub fn server_links_for_everyone(&mut self, links: &[(&str, &str)]) -> Result<(), Error> {
            Ok(write::server_links_for_everyone(&lines(links))?)
        }

        /// Takes this plugin's links for everyone away.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        pub fn clear_server_links_for_everyone(&mut self) -> Result<(), Error> {
            Ok(write::clear_server_links_for_everyone()?)
        }
    }
}
