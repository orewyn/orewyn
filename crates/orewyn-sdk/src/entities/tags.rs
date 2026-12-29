//! The tags of any player or entity, named by its UUID (`host:entities/any`).

use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;

impl Ctx {
    /// Gives a player or an entity a tag at the end of the tick. The `tag=` selector
    /// reads the tag. A tag is one word of at most 1024 bytes. An entity keeps at most
    /// 1024 tags.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn mark(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    ///     for target in targets {
    ///         if !ctx.tags_any(target.uuid)?.iter().any(|t| t == "marked") {
    ///             ctx.add_tag_any(target.uuid, "marked")?;
    ///         }
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = mark;
    /// ```
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or `tag` is no such word.
    pub fn add_tag_any(&mut self, uuid: Uuid, tag: &str) -> Result<(), Error> {
        Ok(any::add_tag(&uuid.to_string(), tag)?)
    }

    /// Takes a tag away from a player or an entity.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or `tag` is no word. See [`Self::add_tag_any`].
    pub fn remove_tag_any(&mut self, uuid: Uuid, tag: &str) -> Result<(), Error> {
        Ok(any::remove_tag(&uuid.to_string(), tag)?)
    }

    /// The sorted tags of a player or an entity, from the last tick. The list is empty
    /// when no entity has the UUID.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn tags_any(&self, uuid: Uuid) -> Result<Vec<String>, Error> {
        let packed = any::tags(&uuid.to_string())?;
        let mut rest = packed.as_slice();
        let mut tags = Vec::new();
        while let Some((length, after)) = rest.split_first_chunk::<4>() {
            let Some((tag, next)) = after.split_at_checked(u32::from_le_bytes(*length) as usize)
            else {
                break;
            };
            tags.push(String::from_utf8_lossy(tag).into_owned());
            rest = next;
        }
        Ok(tags)
    }
}
