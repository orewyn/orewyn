//! Named texts that plugins show each other's players, such as `acme:economy/balance`
//! (`host:placeholders`). The plugin that owns a value sets it for a player when it changes.
//! Any plugin reads it, or fills it into a text. Reading needs `host:placeholders/read`, and
//! you can call it in decide. Setting needs `host:placeholders/write`.
//!
//! A read never calls the other plugin, so one that is slow or traps cannot break your text. A
//! value that nobody set shows the fallback.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn line(ctx: &Ctx, player: PlayerHandle) -> String {
//!     ctx.fill_placeholders(player, "Coins: {acme:economy/balance|0}")
//! }
//! # let _ = line;
//! ```

#[cfg(any(orewyn_worlds, test))]
use alloc::string::String;
#[cfg(any(orewyn_worlds, test))]
use alloc::vec::Vec;

#[cfg(any(orewyn_worlds, test))]
/// A piece of a template: plain text, or a key with its fallback.
#[derive(Debug, PartialEq, Eq)]
enum Piece<'a> {
    Text(&'a str),
    Key { key: &'a str, fallback: &'a str },
}

#[cfg(any(orewyn_worlds, test))]
/// Splits `{vendor:plugin/name|fallback}` out of a text. Braces around anything that is not
/// such a key stay as they are.
fn parse(template: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    let mut rest = template;
    let mut plain = 0;
    while let Some(open) = rest[plain..].find('{').map(|at| at + plain) {
        let inside = &rest[open + 1..];
        let found = inside.find(['{', '}']).and_then(|end| {
            let (body, after) = inside.split_at(end);
            let (key, fallback) = body.split_once('|').unwrap_or((body, ""));
            let is_key =
                key.contains(':') && key.contains('/') && !key.contains(char::is_whitespace);
            after
                .strip_prefix('}')
                .filter(|_| is_key)
                .map(|after| (key, fallback, after))
        });
        let Some((key, fallback, after)) = found else {
            plain = open + 1;
            continue;
        };
        if open > 0 {
            pieces.push(Piece::Text(&rest[..open]));
        }
        pieces.push(Piece::Key { key, fallback });
        rest = after;
        plain = 0;
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest));
    }
    pieces
}

#[cfg(any(orewyn_worlds, test))]
/// Puts the values in place of the keys of a template. `values` has one entry for each key, in
/// the order of the keys.
fn join(pieces: &[Piece<'_>], values: &[Option<String>]) -> String {
    let mut values = values.iter();
    let mut out = String::new();
    for piece in pieces {
        match piece {
            Piece::Text(text) => out.push_str(text),
            Piece::Key { fallback, .. } => {
                let value = values.next().and_then(Option::as_deref);
                out.push_str(value.unwrap_or(fallback));
            }
        }
    }
    out
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;

    use super::{Piece, join, parse};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::placeholders::{read, write};

    impl Ctx {
        /// Sets this plugin's value `name` for a player, one line of at most 256 bytes. Others
        /// read it as `<plugin ID>/<name>` from the next tick on. It stays until it changes,
        /// the player leaves, or this plugin is disabled or reloaded, so set it again then.
        ///
        /// # Errors
        ///
        /// The player is gone, or the name or the value is not allowed.
        pub fn set_placeholder(
            &mut self,
            player: PlayerHandle,
            name: &str,
            value: &str,
        ) -> Result<(), Error> {
            write::set(player.to_wit(), name, value).map_err(Error::new)
        }

        /// Removes this plugin's value `name` for a player.
        ///
        /// # Errors
        ///
        /// The player is gone, or the name is not allowed.
        pub fn clear_placeholder(&mut self, player: PlayerHandle, name: &str) -> Result<(), Error> {
            write::clear(player.to_wit(), name).map_err(Error::new)
        }

        /// The values of at most 64 keys for a player, in one call. A value is `None` for a key
        /// that nobody set.
        ///
        /// # Errors
        ///
        /// The player is gone, or there are too many keys.
        pub fn placeholders(
            &self,
            player: PlayerHandle,
            keys: &[&str],
        ) -> Result<Vec<Option<String>>, Error> {
            let answer = read::get(player.to_wit(), &keys.join("\n")).map_err(Error::new)?;
            let mut lines = answer.split('\n');
            Ok(keys
                .iter()
                .map(|_| {
                    let line = lines.next().and_then(|l| l.strip_prefix('='));
                    line.map(ToString::to_string)
                })
                .collect())
        }

        /// The template with each `{vendor:plugin/name|fallback}` replaced by the player's
        /// value, read in one call. A key without a value, and every key when the read
        /// fails, shows its fallback. The result is plain text: a value comes from another
        /// plugin, so do not parse the result as `MiniMessage`.
        #[must_use]
        pub fn fill_placeholders(&self, player: PlayerHandle, template: &str) -> String {
            let pieces = parse(template);
            let keys: Vec<&str> = pieces
                .iter()
                .filter_map(|p| match p {
                    Piece::Key { key, .. } => Some(*key),
                    Piece::Text(_) => None,
                })
                .collect();
            if keys.is_empty() {
                return join(&pieces, &[]);
            }
            let values = self.placeholders(player, &keys).unwrap_or_default();
            join(&pieces, &values)
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use alloc::vec;

    use super::{join, parse};

    #[test]
    fn keys_are_filled_and_other_braces_stay() {
        let pieces = parse("{a} {x:y/coins|0} { x:y/no {z:w/name}{q:r/s|none}}");
        let values = vec![Some("12".to_string()), None, None];
        assert_eq!(join(&pieces, &values), "{a} 12 { x:y/no none}");
    }
}
