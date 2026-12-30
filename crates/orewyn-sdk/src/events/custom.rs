//! Events whose body is bytes.

use super::fact_payloads::fact;
use super::{
    AdvancementDone, AdvancementLoad, AdvancementRevoke, AdvancementReward, Event, ItemFlow,
    LootLoad, LootMap, PlayerExertion, Raised, RecipeLoad, StatisticChange,
};
use alloc::vec::Vec;

/// An event with a payload of bytes: one of the platform's, or a plugin's own.
pub(super) fn custom(event: &str, payload: Vec<u8>) -> Raised {
    let known = match event {
        LootLoad::NAME => Some(Raised::LootLoad(LootLoad)),
        LootMap::NAME => LootMap::from_payload(&payload).map(Raised::LootMap),
        RecipeLoad::NAME => Some(Raised::RecipeLoad(RecipeLoad)),
        AdvancementLoad::NAME => Some(Raised::AdvancementLoad(AdvancementLoad)),
        AdvancementReward::NAME => {
            AdvancementReward::from_payload(&payload).map(Raised::AdvancementReward)
        }
        AdvancementDone::NAME => {
            AdvancementDone::from_payload(&payload).map(Raised::AdvancementDone)
        }
        AdvancementRevoke::NAME => {
            AdvancementRevoke::from_payload(&payload).map(Raised::AdvancementRevoke)
        }
        ItemFlow::NAME => ItemFlow::from_payload(&payload).map(Raised::ItemFlow),
        PlayerExertion::NAME => PlayerExertion::from_payload(&payload).map(Raised::PlayerExertion),
        StatisticChange::NAME => {
            StatisticChange::from_payload(&payload).map(Raised::StatisticChange)
        }
        _ => fact(event, &payload),
    };
    known.unwrap_or_else(|| Raised::Custom {
        event: event.into(),
        payload,
    })
}
