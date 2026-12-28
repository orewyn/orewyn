//! `riding <who>`: what `riding_any` says of each entity that the selector names.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use orewyn::Uuid;

use orewyn::cmd::Entity;
use orewyn::prelude::*;

/// Tells every player one line with a part for each of `who`. A vehicle or rider that `who`
/// does not name is `?`.
pub fn tell(ctx: &mut Ctx, who: &[Entity]) -> Result<(), Error> {
    let mut labels = Vec::new();
    for one in who {
        let label = match one.player {
            Some(player) => ctx.player_name(player)?,
            None => one.kind.trim_start_matches("minecraft:").into(),
        };
        labels.push((one.uuid.parse::<Uuid>()?, label));
    }
    let label = |uuid: &Uuid| {
        let found = labels.iter().find(|(known, _)| known == uuid);
        found.map_or("?", |(_, label)| label.as_str())
    };
    let mut parts = Vec::new();
    for (uuid, name) in &labels {
        let part = match ctx.riding_any(*uuid)? {
            Some(seating) => {
                let vehicle = seating.vehicle.as_ref().map_or("-", label);
                let riders: Vec<&str> = seating.riders.iter().map(label).collect();
                let riders = riders.join(",");
                format!("{name} in {} on {vehicle} with [{riders}]", seating.world)
            }
            None => format!("{name} nowhere"),
        };
        parts.push(part);
    }
    let line = format!("riding: {};", parts.join("; "));
    let players = ctx.online_players()?;
    players.into_iter().try_for_each(|p| ctx.tell(p, &line))
}
