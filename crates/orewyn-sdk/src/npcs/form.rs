//! What entity an NPC appears as.

mod combat;
mod enderman;
mod shulker;

use alloc::string::String;

use orewyn_shared::world::tag::{Compound, Tag};

use super::pose::NpcPose;

#[cfg(orewyn_worlds)]
use crate::blocks::BlockState;
#[cfg(orewyn_worlds)]
use crate::entities::EntityData;

/// The entity that an NPC appears as, with [`Ctx::npc_look`](crate::ctx::Ctx::npc_look).
/// A value that the kind does not have is refused there. Names, such as of a
/// variant or a dye colour, are vanilla's, without `minecraft:`.
///
/// ```
/// use orewyn::npcs::{NpcForm, NpcPose};
///
/// let lamb = NpcForm::new("sheep").baby().color("pink");
/// let smith = NpcForm::new("villager").profession("toolsmith").level(5);
/// let giant = NpcForm::new("player").scale(3.0).pose(NpcPose::Sleeping);
/// # let _ = (lamb, smith, giant);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct NpcForm {
    pub(crate) kind: String,
    pub(super) values: Compound,
    #[cfg(orewyn_worlds)]
    pub(super) display: Option<EntityData>,
}

impl NpcForm {
    /// An entity of this vanilla type, such as `cow` or `player`, as it spawns.
    #[must_use]
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            values: Compound::new(),
            #[cfg(orewyn_worlds)]
            display: None,
        }
    }

    fn set(mut self, key: &str, value: Tag) -> Self {
        self.values.insert(key.into(), value);
        self
    }

    fn named(self, key: &str, name: &str) -> Self {
        self.set(key, Tag::String(name.into()))
    }

    fn number(self, key: &str, value: u32) -> Self {
        self.set(key, Tag::Int(i32::try_from(value).unwrap_or(i32::MAX)))
    }

    fn flag(self, key: &str, on: bool) -> Self {
        self.set(key, Tag::Byte(on.into()))
    }

    /// How big a living entity or player is: 1 as vanilla has it, 0.0625 to 16.
    #[must_use]
    pub fn scale(self, scale: f32) -> Self {
        self.set("scale", Tag::Float(scale))
    }

    /// The pose it keeps.
    #[must_use]
    pub fn pose(self, pose: NpcPose) -> Self {
        self.named("pose", pose.name())
    }

    /// The young of an animal, villager, zombie or piglin.
    #[must_use]
    pub fn baby(self) -> Self {
        self.flag("baby", true)
    }

    /// The variant of the mob. It applies to a `cat` (such as `siamese`), `wolf` (such as `ashen`),
    /// `cow`, `pig`, `chicken` or `frog` (`cold`, `temperate`, `warm`).
    /// It also applies to a `zombie_nautilus`, `axolotl`, `fox` (`red`, `snow`), `llama`,
    /// `mooshroom` (`red`, `brown`), `parrot`, `rabbit` or `salmon` (`small`, `medium`, `large`).
    #[must_use]
    pub fn variant(self, name: &str) -> Self {
        self.named("variant", name)
    }

    /// The dye colour of a `sheep` or `shulker`, or the colour of a `horse`.
    #[must_use]
    pub fn color(self, name: &str) -> Self {
        self.named("color", name)
    }

    /// The markings of a `horse`: `none`, `white`, `white_field`, `white_dots`
    /// or `black_dots`.
    #[must_use]
    pub fn markings(self, name: &str) -> Self {
        self.named("markings", name)
    }

    /// The dye colour of the collar of a tamed `wolf` or `cat`.
    #[must_use]
    pub fn collar_color(self, name: &str) -> Self {
        self.named("collar_color", name)
    }

    /// A `wolf`, `cat` or `parrot` that has an owner.
    #[must_use]
    pub fn tamed(self) -> Self {
        self.flag("tamed", true)
    }

    /// A sitting `wolf`, `cat`, `parrot` or `fox`.
    #[must_use]
    pub fn sitting(self) -> Self {
        self.flag("sitting", true)
    }

    /// A sleeping `fox`.
    #[must_use]
    pub fn sleeping(self) -> Self {
        self.flag("sleeping", true)
    }

    /// A crouching `fox`.
    #[must_use]
    pub fn crouching(self) -> Self {
        self.flag("crouching", true)
    }

    /// A `fox` that tilts its head.
    #[must_use]
    pub fn interested(self) -> Self {
        self.flag("interested", true)
    }

    /// A `fox` in the air of its pounce.
    #[must_use]
    pub fn pouncing(self) -> Self {
        self.flag("pouncing", true)
    }

    /// A `fox` with its head in the snow.
    #[must_use]
    pub fn faceplanted(self) -> Self {
        self.flag("faceplanted", true)
    }

    /// A shorn `sheep` or `bogged`.
    #[must_use]
    pub fn sheared(self) -> Self {
        self.flag("sheared", true)
    }

    /// The profession of a `villager` or `zombie_villager`, such as `librarian`.
    #[must_use]
    pub fn profession(self, name: &str) -> Self {
        self.named("profession", name)
    }

    /// The biome of the clothes of a `villager` or `zombie_villager`: `plains`
    /// unless set.
    #[must_use]
    pub fn villager_type(self, name: &str) -> Self {
        self.named("villager_type", name)
    }

    /// The level of a villager's badge, 1 (stone) to 5 (diamond).
    #[must_use]
    pub fn level(self, level: u32) -> Self {
        self.number("level", level)
    }

    /// The size of a `slime`, `magma_cube` or `sulfur_cube` (1 to 127) or a
    /// `phantom` (0 to 64).
    #[must_use]
    pub fn size(self, size: u32) -> Self {
        self.number("size", size)
    }

    /// A charged `creeper`, `blaze` or `ghast`.
    #[must_use]
    pub fn charged(self) -> Self {
        self.flag("charged", true)
    }

    /// Whether a `snow_golem` wears its pumpkin, as it does unless set.
    #[must_use]
    pub fn pumpkin(self, on: bool) -> Self {
        self.flag("pumpkin", on)
    }

    /// A `polar_bear` that rears up.
    #[must_use]
    pub fn standing(self) -> Self {
        self.flag("standing", true)
    }

    /// A `bat` that hangs from a ceiling.
    #[must_use]
    pub fn resting(self) -> Self {
        self.flag("resting", true)
    }

    /// A small `armor_stand`.
    #[must_use]
    pub fn small(self) -> Self {
        self.flag("small", true)
    }

    /// An `armor_stand` with arms.
    #[must_use]
    pub fn arms(self) -> Self {
        self.flag("arms", true)
    }

    /// An `armor_stand` without its base plate.
    #[must_use]
    pub fn no_base_plate(self) -> Self {
        self.flag("no_base_plate", true)
    }

    /// The block of a `falling_block`, or what a `block_display` shows.
    #[cfg(orewyn_worlds)]
    #[must_use]
    pub fn block(self, state: BlockState) -> Self {
        self.number("block_state", state.0)
    }

    /// What a display, an `interaction` or an `item` entity shows.
    #[cfg(orewyn_worlds)]
    #[must_use]
    pub fn display(mut self, data: EntityData) -> Self {
        self.display = Some(data);
        self
    }
}
