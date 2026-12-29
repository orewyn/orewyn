//! What a plugin sets on its display and interaction entities.

use alloc::vec::Vec;

use orewyn_shared::nbt;
use orewyn_shared::world::tag::{Compound, Tag};

use crate::blocks::BlockState;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{self, Item};
use crate::text::Text;
use crate::world::host::entities::write;

use super::choices::{ItemContext, TextAlignment};

/// The values to set with [`Ctx::describe_entity`]. A value that is not set keeps
/// what the entity has, and a value that the entity type does not have is refused.
///
/// ```
/// use orewyn::entities::{Billboard, EntityData};
/// use orewyn::prelude::*;
///
/// let sign = EntityData::new()
///     .text(&text!("Shop").color("gold"))
///     .billboard(Billboard::Center)
///     .scale([2.0; 3]);
/// # let _ = sign;
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityData {
    values: Compound,
    item: Option<Item>,
    style: Option<i8>,
}

pub(super) fn floats(numbers: &[f32]) -> Tag {
    Tag::List(numbers.iter().map(|&v| Tag::Float(v)).collect())
}

fn byte_array(bytes: &[u8]) -> Tag {
    Tag::ByteArray(bytes.iter().map(|b| b.cast_signed()).collect())
}

pub(super) fn int(value: u32) -> Tag {
    Tag::Int(i32::try_from(value).unwrap_or(i32::MAX))
}

impl EntityData {
    /// Nothing set yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn set(mut self, key: &str, value: Tag) -> Self {
        self.values.insert(key.into(), value);
        self
    }

    /// The block of a `block_display`.
    #[must_use]
    pub fn block(self, state: BlockState) -> Self {
        self.set("block_state", int(state.0))
    }

    /// The item of an `item_display`.
    #[must_use]
    pub fn item(mut self, item: Item) -> Self {
        self.item = Some(item);
        self
    }

    /// How an `item_display` holds its item.
    #[must_use]
    pub fn item_context(self, context: ItemContext) -> Self {
        self.set("item_display", Tag::Byte(context as i8))
    }

    /// The words of a `text_display`. `\n` starts a line.
    #[must_use]
    pub fn text(self, text: &Text) -> Self {
        self.set("text", byte_array(&text.to_wire()))
    }

    /// Where a `text_display` breaks its lines, in pixels: 200 at first.
    #[must_use]
    pub fn line_width(self, pixels: u32) -> Self {
        self.set("line_width", int(pixels))
    }

    /// The colour behind a `text_display` as `0xAARRGGBB`. 0 shows none.
    #[must_use]
    pub fn background(self, argb: u32) -> Self {
        self.set("background", Tag::Int(argb.cast_signed()))
    }

    /// How solid the text of a `text_display` is: 255 at first.
    #[must_use]
    pub fn text_opacity(self, opacity: u8) -> Self {
        self.set("text_opacity", Tag::Byte(opacity.cast_signed()))
    }

    fn style(mut self, bits: i8) -> Self {
        self.style = Some(self.style.unwrap_or(0) | bits);
        self
    }

    /// Draws the text of a `text_display` with a shadow. This, [`see_through`],
    /// [`default_background`] and [`align`] are set together: a call that sets
    /// one of them turns off those it does not set.
    ///
    /// [`see_through`]: Self::see_through
    /// [`default_background`]: Self::default_background
    /// [`align`]: Self::align
    #[must_use]
    pub fn text_shadow(self) -> Self {
        self.style(1)
    }

    /// Shows a `text_display` through blocks.
    #[must_use]
    pub fn see_through(self) -> Self {
        self.style(2)
    }

    /// Takes the background of chat for a `text_display`.
    #[must_use]
    pub fn default_background(self) -> Self {
        self.style(4)
    }

    /// Where the lines of a `text_display` start.
    #[must_use]
    pub fn align(mut self, alignment: TextAlignment) -> Self {
        let sides = TextAlignment::Left as i8 | TextAlignment::Right as i8;
        self.style = self.style.map(|bits| bits & !sides);
        self.style(alignment as i8)
    }

    /// The box of an entity in blocks. For an `interaction` it is what a player
    /// can click, 1 by 1 at first. For a display it is what the client culls by,
    /// where 0 never culls.
    #[must_use]
    pub fn size(self, width: f32, height: f32) -> Self {
        self.set("width", Tag::Float(width))
            .set("height", Tag::Float(height))
    }

    /// Whether a click on an `interaction` swings the player's arm.
    #[must_use]
    pub fn response(self, response: bool) -> Self {
        self.set("response", Tag::Byte(response.into()))
    }

    /// Outlines the entity, seen through blocks.
    #[must_use]
    pub fn glowing(self, glowing: bool) -> Self {
        self.set("glowing", Tag::Byte(glowing.into()))
    }

    /// The values, with the item and the text style packed.
    pub(crate) fn compound(&self) -> Result<Compound, Error> {
        let mut values = self.values.clone();
        if let Some(item) = &self.item {
            let mut packed = Vec::new();
            items::pack(&mut packed, 0, Some(item))?;
            values.insert("item".into(), byte_array(&packed));
        }
        if let Some(style) = self.style {
            values.insert("style_flags".into(), Tag::Byte(style));
        }
        Ok(values)
    }

    /// The bytes that `host:entities/write.describe` takes.
    fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        Ok(nbt::write_unnamed(&self.compound()?))
    }
}

impl Ctx {
    /// Sets how a display or interaction entity of this plugin looks and how big
    /// it is, or whether any of its entities glows. Needs `host:entities/write`.
    /// Spawn and describe in one call: clients see it as described from the start.
    ///
    /// ```
    /// use orewyn::entities::EntityData;
    /// use orewyn::prelude::*;
    ///
    /// fn hologram(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     ctx.spawn_entity(world, 1, "text_display", [0.5, 66.0, 0.5], [0.0, 0.0])?;
    ///     ctx.describe_entity(world, 1, &EntityData::new().text(&text!("Hello")))
    /// }
    /// # let _ = hologram;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, there is no such entity or its type does not have
    /// one of the values. Also when a value is out of range or the item does not exist.
    pub fn describe_entity(
        &mut self,
        world: WorldHandle,
        number: u32,
        data: &EntityData,
    ) -> Result<(), Error> {
        Ok(write::describe(world.to_wit(), number, &data.to_bytes()?)?)
    }
}
