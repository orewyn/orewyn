//! The attribute modifiers of players, mobs and any entity.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::uuid::Uuid;
use crate::world::host::entities::any;
use crate::world::host::players::{change, state};
use crate::world::host::types::attributes as wit;

/// How an [`AttributeModifier`] changes the value. All of one kind apply before the next.
// closed: the three operations of vanilla
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierOperation {
    /// Adds the amount to the base value.
    AddValue,
    /// Adds the amount times the base value with all [`Self::AddValue`] amounts.
    AddMultipliedBase,
    /// Multiplies everything before it by 1 plus the amount.
    AddMultipliedTotal,
}

/// A change of an attribute that has its own ID, as vanilla's `attribute ... modifier`.
#[derive(Debug, Clone, PartialEq)]
pub struct AttributeModifier {
    /// `namespace:path`, such as `acme:boots`. One without a namespace is in `minecraft`.
    pub id: String,
    /// What it adds, or the part that it adds.
    pub amount: f64,
    /// How.
    pub operation: ModifierOperation,
}

impl AttributeModifier {
    fn to_wit(&self) -> wit::AttributeModifier {
        let operation = match self.operation {
            ModifierOperation::AddValue => wit::ModifierOperation::AddValue,
            ModifierOperation::AddMultipliedBase => wit::ModifierOperation::AddMultipliedBase,
            ModifierOperation::AddMultipliedTotal => wit::ModifierOperation::AddMultipliedTotal,
        };
        wit::AttributeModifier {
            id: self.id.clone(),
            amount: self.amount,
            operation,
        }
    }

    fn from_wit(modifier: wit::AttributeModifier) -> Self {
        let operation = match modifier.operation {
            wit::ModifierOperation::AddValue => ModifierOperation::AddValue,
            wit::ModifierOperation::AddMultipliedBase => ModifierOperation::AddMultipliedBase,
            wit::ModifierOperation::AddMultipliedTotal => ModifierOperation::AddMultipliedTotal,
        };
        Self {
            id: modifier.id,
            amount: modifier.amount,
            operation,
        }
    }
}

impl Ctx {
    /// The value of any attribute of a player, as the last tick left it. It is the base with
    /// what items, enchantments, effects, sprinting, creative mode and plugins add.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn hits(ctx: &mut Ctx, player: PlayerHandle) -> Result<f64, Error> {
    ///     ctx.attribute_value(player, "attack_damage")
    /// }
    /// # let _ = hits;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or the game has no such attribute.
    pub fn attribute_value(&self, player: PlayerHandle, name: &str) -> Result<f64, Error> {
        Ok(state::attribute_value(player.to_wit(), name)?)
    }

    /// The value of any attribute of any player or mob, as [`Self::attribute_value`] gives
    /// it. Needs `host:entities/any`.
    ///
    /// # Errors
    ///
    /// When no player or mob has the UUID, the game has no such attribute, or the base is
    /// one that [`Self::attribute_any`] does not know.
    pub fn attribute_value_any(&self, uuid: Uuid, name: &str) -> Result<f64, Error> {
        let uuid = alloc::format!("{uuid}");
        Ok(any::attribute_value(&uuid, name)?)
    }

    /// The modifiers that plugins added to an attribute of a player, as the last tick left
    /// them, in the order they were added. Those of items and effects are not listed.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the game has no such attribute.
    pub fn attribute_modifiers(
        &self,
        player: PlayerHandle,
        name: &str,
    ) -> Result<Vec<AttributeModifier>, Error> {
        let all = state::attribute_modifiers(player.to_wit(), name)?;
        Ok(all.into_iter().map(AttributeModifier::from_wit).collect())
    }

    /// Adds a modifier to an attribute of a player, or replaces the one with its ID. It
    /// lasts until it is removed, and is saved with the player. An attribute keeps 64
    /// modifiers of plugins at most, and drops a new one past that.
    ///
    /// ```
    /// use orewyn::prelude::*;
    /// use orewyn::players::{AttributeModifier, ModifierOperation};
    ///
    /// fn hurry(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ///     let modifier = AttributeModifier {
    ///         id: "acme:hurry".into(),
    ///         amount: 0.2,
    ///         operation: ModifierOperation::AddMultipliedTotal,
    ///     };
    ///     ctx.add_attribute_modifier(player, "movement_speed", &modifier)
    /// }
    /// # let _ = hurry;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, the game has no such attribute, the ID is no
    /// `namespace:path` or the amount is not finite.
    pub fn add_attribute_modifier(
        &mut self,
        player: PlayerHandle,
        name: &str,
        modifier: &AttributeModifier,
    ) -> Result<(), Error> {
        let player = player.to_wit();
        Ok(change::add_attribute_modifier(
            player,
            name,
            &modifier.to_wit(),
        )?)
    }

    /// Takes the modifier with `id` off an attribute of a player. Does nothing when there
    /// is none.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the game has no such attribute or the ID is no
    /// `namespace:path`.
    pub fn remove_attribute_modifier(
        &mut self,
        player: PlayerHandle,
        name: &str,
        id: &str,
    ) -> Result<(), Error> {
        Ok(change::remove_attribute_modifier(
            player.to_wit(),
            name,
            id,
        )?)
    }

    /// Adds or replaces a modifier of any player or mob, as
    /// [`Self::add_attribute_modifier`] does, until it is removed. It is saved with the
    /// entity, and a mob heeds those of the attributes that
    /// [`Self::set_attribute_any`] names. Needs `host:entities/any`.
    ///
    /// # Errors
    ///
    /// When the game has no such attribute, the ID is no `namespace:path` or the
    /// amount is not finite.
    pub fn add_attribute_modifier_any(
        &mut self,
        uuid: Uuid,
        name: &str,
        modifier: &AttributeModifier,
    ) -> Result<(), Error> {
        let uuid = alloc::format!("{uuid}");
        Ok(any::add_attribute_modifier(
            &uuid,
            name,
            &modifier.to_wit(),
        )?)
    }

    /// Takes the modifier with `id` off an attribute of any player or mob. Does nothing
    /// when there is none. Needs `host:entities/any`.
    ///
    /// # Errors
    ///
    /// When the game has no such attribute or the ID is no `namespace:path`.
    pub fn remove_attribute_modifier_any(
        &mut self,
        uuid: Uuid,
        name: &str,
        id: &str,
    ) -> Result<(), Error> {
        let uuid = alloc::format!("{uuid}");
        Ok(any::remove_attribute_modifier(&uuid, name, id)?)
    }

    /// The base value of an attribute of any player or mob, without what modifiers,
    /// effects and items add, as the last tick left it. The base of a mob is what a plugin
    /// set, else what the mob has of its own, else the default of the attribute. Needs
    /// `host:entities/any`.
    ///
    /// # Errors
    ///
    /// When no player or mob has the UUID, or the game has no such attribute. Also
    /// for the `movement_speed` or `max_health` of a mob that has none of its own or its type.
    pub fn attribute_any(&self, uuid: Uuid, name: &str) -> Result<f64, Error> {
        let uuid = alloc::format!("{uuid}");
        Ok(any::attribute(&uuid, name)?)
    }

    /// The modifiers that plugins added to an attribute of any player or mob, as
    /// [`Self::attribute_modifiers`] gives them. Needs `host:entities/any`.
    ///
    /// # Errors
    ///
    /// When no player or mob has the UUID or the game has no such attribute.
    pub fn attribute_modifiers_any(
        &self,
        uuid: Uuid,
        name: &str,
    ) -> Result<Vec<AttributeModifier>, Error> {
        let uuid = alloc::format!("{uuid}");
        let all = any::attribute_modifiers(&uuid, name)?;
        Ok(all.into_iter().map(AttributeModifier::from_wit).collect())
    }
}
