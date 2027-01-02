//! The deeds that only a plugin knows of, as it tells them.

use super::{DeedBlock, DeedBlow, DeedEntity, DeedItem};

/// Something that a plugin ran and that counts for the player's advancements.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ToldDeed {
    /// A raid ended with the player as a hero.
    HeroOfTheVillage,
    /// They killed a raid captain.
    VoluntaryExile,
    /// They cured a zombie villager.
    CuredZombieVillager {
        /// The zombie that it was.
        zombie: Box<DeedEntity>,
        /// The villager that it is now.
        villager: Box<DeedEntity>,
    },
    /// They destroyed a bee nest or a beehive.
    BeeNestDestroyed {
        /// The block as it was.
        block: DeedBlock,
        /// What broke it, `None` for a bare hand.
        tool: Option<DeedItem>,
        /// The bees that were inside.
        bees: u32,
    },
    /// A sculk catalyst bloomed where a mob that they killed died.
    KillNearSculkCatalyst {
        /// What the mob was, as it died.
        victim: Box<DeedEntity>,
        /// The blow that killed it.
        blow: DeedBlow,
    },
    /// A crafter near them made a recipe.
    CrafterCrafted {
        /// The recipe's ID.
        recipe: String,
        /// The stacks that it was made of.
        ingredients: Vec<DeedItem>,
    },
}
