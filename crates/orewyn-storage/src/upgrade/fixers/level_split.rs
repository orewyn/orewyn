//! The parts of step 4771 that reshape one group of `level.dat` keys each.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::{bool_tag, rename_key};
use crate::storage::upgrade::fixer::FixError;
use crate::storage::upgrade::nbt::{child, each};
use crate::storage::upgrade::nbt_values::{flag, int_or, list};

const DRAGON: [(&str, &str); 6] = [
    ("NeedsStateScanning", "needs_state_scanning"),
    ("DragonKilled", "dragon_killed"),
    ("PreviouslyKilled", "previously_killed"),
    ("Dragon", "dragon_uuid"),
    ("ExitPortalLocation", "exit_portal_location"),
    ("Gateways", "gateways"),
];

pub(super) fn dragon_fight(level: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(level, "DragonFight", "dragon_fight");
    child(level, "dragon_fight", |fight| {
        for (old, new) in DRAGON {
            rename_key(fight, old, new);
        }
        if flag(fight, "IsRespawning") {
            fight.insert("respawn_stage", Nbt::String("start".to_owned()));
            fight.insert("respawn_time", Nbt::Int(0));
        }
        fight.remove("IsRespawning");
        Ok(())
    })
}

pub(super) fn wandering_trader(level: &mut NbtCompound) {
    let data = NbtCompound::new()
        .with(
            "spawn_delay",
            Nbt::Int(int_or(level, "WanderingTraderSpawnDelay", 24000)),
        )
        .with(
            "spawn_chance",
            Nbt::Int(int_or(level, "WanderingTraderSpawnChance", 25)),
        );
    for key in [
        "WanderingTraderSpawnDelay",
        "WanderingTraderSpawnChance",
        "WanderingTraderId",
    ] {
        level.remove(key);
    }
    level.insert("wandering_trader_migration_data", Nbt::Compound(data));
}

pub(super) fn weather(level: &mut NbtCompound) {
    let mut data = NbtCompound::new();
    for (old, new) in [
        ("clearWeatherTime", "clear_weather_time"),
        ("rainTime", "rain_time"),
        ("thunderTime", "thunder_time"),
    ] {
        data.insert(new, Nbt::Int(int_or(level, old, 0)));
        level.remove(old);
    }
    for key in ["raining", "thundering"] {
        data.insert(key, bool_tag(flag(level, key)));
        level.remove(key);
    }
    level.insert("weather_data", Nbt::Compound(data));
}

pub(super) fn scheduled_events(level: &mut NbtCompound) -> Result<(), FixError> {
    each(level, "ScheduledEvents", |event| {
        rename_key(event, "Name", "id");
        rename_key(event, "TriggerTime", "trigger_time");
        rename_key(event, "Callback", "callback");
        child(event, "callback", |c| {
            rename_key(c, "Type", "type");
            rename_key(c, "Name", "id");
            Ok(())
        })
    })?;
    let events = match level.remove("ScheduledEvents") {
        Some(events @ Nbt::List(_)) => events,
        _ => list("ScheduledEvents", Vec::new())?,
    };
    let data = NbtCompound::new().with("events", events);
    level.insert("scheduled_events", Nbt::Compound(data));
    Ok(())
}

pub(super) fn world_gen_settings(level: &mut NbtCompound) -> Result<(), FixError> {
    rename_key(level, "WorldGenSettings", "world_gen_settings");
    child(level, "world_gen_settings", |w| {
        rename_key(w, "generate_features", "generate_structures");
        Ok(())
    })
}
