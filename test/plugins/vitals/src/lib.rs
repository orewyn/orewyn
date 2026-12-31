//! The test plugin of `host:players/state` and `host:players/change`: each
//! command changes the sender's body, and `/report` says what a plugin reads.
#![no_std]

use orewyn::players::{AttributeModifier, ModifierOperation};
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:vitals")]
#[derive(Default)]
struct Body {
    /// Whose next move to say, so that a push shows that it came first.
    pushed: Vec<PlayerHandle>,
}

fn report(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    let v = ctx.vitals(player)?;
    let effects: Vec<String> = ctx
        .effects(player)?
        .iter()
        .map(|e| format!("{} {}", e.name, e.amplifier))
        .collect();
    Ok(format!(
        "health {}/{} food {} saturation {} level {} progress {} total {} effects [{}] speed {}",
        v.health,
        v.max_health,
        v.food,
        v.saturation,
        v.level,
        v.progress,
        v.total_experience,
        effects.join(","),
        ctx.attribute(player, "movement_speed")?,
    ))
}

/// The full values of three attributes.
fn values(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    Ok(format!(
        "damage {:.3} speed {:.3} armor {}",
        ctx.attribute_value(player, "attack_damage")?,
        ctx.attribute_value(player, "movement_speed")?,
        ctx.attribute_value(player, "minecraft:armor")?,
    ))
}

fn hurt(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.set_food(player, 6)?;
    ctx.set_saturation(player, 0.0)?;
    ctx.set_health(player, 5.0)
}

fn mend(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.set_health(player, 100.0)?;
    ctx.set_food(player, 20)?;
    ctx.set_saturation(player, 7.0)
}

fn levels(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.set_level(player, 5)?;
    ctx.set_progress(player, 0.5)?;
    ctx.give_experience(player, 2)
}

/// Two changes in one tick, which both count.
fn twice(ctx: &mut Ctx, player: PlayerHandle, amount: i32, levels: bool) -> Result<(), Error> {
    ctx.add_experience(player, amount, levels)?;
    ctx.add_experience(player, amount, levels)
}

fn boost(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.add_effect(player, "speed", 1, 600, false)?;
    ctx.add_effect(player, "minecraft:night_vision", 0, -1, false)?;
    ctx.set_attribute(player, "movement_speed", 0.25)?;
    ctx.set_attribute(player, "minecraft:max_health", 30.0)
}

fn calm(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.remove_effect(player, "speed")?;
    ctx.clear_effects(player)?;
    ctx.reset_attribute(player, "movement_speed")?;
    ctx.reset_attribute(player, "max_health")
}

fn modifier(id: &str, amount: f64, operation: ModifierOperation) -> AttributeModifier {
    AttributeModifier {
        id: id.into(),
        amount,
        operation,
    }
}

/// Two modifiers of speed, the second of which replaces its first form, and one of health.
fn modify(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    use ModifierOperation::{AddMultipliedTotal, AddValue};
    let speed = "movement_speed";
    ctx.add_attribute_modifier(player, speed, &modifier("test:more", 0.1, AddValue))?;
    ctx.add_attribute_modifier(
        player,
        speed,
        &modifier("test:twice", 3.0, AddMultipliedTotal),
    )?;
    ctx.add_attribute_modifier(
        player,
        speed,
        &modifier("test:twice", 1.0, AddMultipliedTotal),
    )?;
    ctx.add_attribute_modifier(
        player,
        "max_health",
        &modifier("test:hearts", 10.0, AddValue),
    )
}

fn modifiers(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    let all = ctx.attribute_modifiers(player, "movement_speed")?;
    let all: Vec<String> = all
        .iter()
        .map(|m| format!("{} {} {:?}", m.id, m.amount, m.operation))
        .collect();
    Ok(format!(
        "max {} speed {} [{}]",
        ctx.vitals(player)?.max_health,
        ctx.attribute(player, "movement_speed")?,
        all.join(", "),
    ))
}

fn unmodify(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    ctx.remove_attribute_modifier(player, "movement_speed", "test:more")?;
    ctx.remove_attribute_modifier(player, "movement_speed", "test:twice")?;
    ctx.remove_attribute_modifier(player, "max_health", "test:hearts")
}

/// What the host says to calls that it refuses.
fn refused(ctx: &mut Ctx, player: PlayerHandle) -> String {
    let said = [
        ctx.set_health(player, -1.0),
        ctx.set_food(player, 21),
        ctx.set_progress(player, 1.0),
        ctx.add_effect(player, "flying", 0, 20, true),
        ctx.add_effect(player, "speed", 0, 0, true),
        ctx.set_attribute(player, "wings", 5.0),
        ctx.set_attribute(player, "gravity", 2.0),
        ctx.set_velocity(player, [0.0, 4.0, 0.0]),
        ctx.add_attribute_modifier(
            player,
            "gravity",
            &modifier("Test", 1.0, ModifierOperation::AddValue),
        ),
        ctx.add_attribute_modifier(
            player,
            "gravity",
            &modifier("test:big", f64::INFINITY, ModifierOperation::AddValue),
        ),
    ];
    let said: Vec<String> = said
        .into_iter()
        .map(|r| r.map_or_else(|e| e.to_string(), |()| "ok".to_string()))
        .collect();
    said.join("; ")
}

#[orewyn::handlers(id = "test:vitals")]
impl Body {
    #[orewyn::react("orewyn:player/push")]
    fn push(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPush>) {
        let Vec3 { x, y, z } = r.event.velocity;
        let kind = if r.event.adds { "add" } else { "set" };
        let text = format!("push {kind} {x:.2} {y:.2} {z:.2}");
        self.pushed.push(r.event.player);
        let _ = ctx.tell(r.event.player, &text);
    }

    #[orewyn::react("orewyn:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        if let Some(at) = self.pushed.iter().position(|&p| p == r.event.player) {
            self.pushed.swap_remove(at);
            let _ = ctx.tell(r.event.player, "move");
        }
    }

    #[orewyn::command("body <what:word>", needs_player)]
    fn body(&mut self, ctx: &mut Ctx, cmd: &Command, what: &str) -> Result<String, Error> {
        let player = cmd.player()?;
        match what {
            "report" => return report(ctx, player),
            "values" => return values(ctx, player),
            "strong" => ctx.set_attribute(player, "attack_damage", 3.0)?,
            "armored" => ctx.set_attribute(player, "armor", 20.0)?,
            "refused" => return Ok(refused(ctx, player)),
            "modifiers" => return modifiers(ctx, player),
            "modify" => modify(ctx, player)?,
            "unmodify" => unmodify(ctx, player)?,
            "hurt" => hurt(ctx, player)?,
            "mend" => mend(ctx, player)?,
            "levels" => levels(ctx, player)?,
            "add" => twice(ctx, player, 2, true)?,
            "take" => twice(ctx, player, -1, false)?,
            "spend" => twice(ctx, player, -100, true)?,
            "boost" => boost(ctx, player)?,
            "calm" => calm(ctx, player)?,
            "launch" => ctx.set_velocity(player, [0.5, 1.5, 0.0])?,
            "waypoints" => return waypoints(ctx),
            "blur" => ctx.add_post_effect(player, "minecraft:blur")?,
            "creeper" => ctx.add_post_effect(player, "minecraft:creeper")?,
            "unblur" => ctx.remove_post_effect(player, "minecraft:blur")?,
            "unveil" => ctx.clear_post_effects(player)?,
            "effects" => return Ok(format!("effects {}", ctx.post_effects(player)?.join(" "))),
            "unnamed" => return Ok(unnamed(ctx, player)),
            "misprint" => return Ok(misprint(ctx, player)),
            "paint" => ctx.set_waypoint(player, Some(0x12_3456), "bowtie")?,
            "unpaint" => ctx.set_waypoint(player, None, "minecraft:default")?,
            "rest" => ctx.set_cooldown(player, "minecraft:snowball", 200)?,
            "brief" => ctx.set_cooldown(player, "snowball", 10)?,
            "ready" => ctx.set_cooldown(player, "minecraft:snowball", 0)?,
            "dash" => ctx.set_cooldown(player, "test:dash", 200)?,
            "wall" => ctx.set_cooldown(player, "minecraft:stone", 200)?,
            "resting" => return resting(ctx, player),
            "nogroup" => return Ok(no_group(ctx, player)),
            "kill" => ctx.set_health(player, 0.0)?,
            _ => return Ok("unknown".to_string()),
        }
        Ok(format!("done {what}"))
    }
}

fn waypoints(ctx: &mut Ctx) -> Result<String, Error> {
    let mut lines = Vec::new();
    for (player, waypoint) in ctx.waypoints()? {
        let name = ctx.player_name(player)?;
        let color = waypoint
            .color
            .map_or("none".to_string(), |c| format!("{c:06x}"));
        lines.push(format!("{name}={color},{}", waypoint.style));
    }
    lines.sort();
    Ok(format!("waypoints {}", lines.join(" ")))
}

/// The ticks left of the snowball, of `test:dash` and of the ender pearl.
fn resting(ctx: &mut Ctx, player: PlayerHandle) -> Result<String, Error> {
    let left = |group| ctx.cooldown(player, group);
    Ok(format!(
        "resting {} {} {}",
        left("minecraft:snowball")?,
        left("test:dash")?,
        left("minecraft:ender_pearl")?
    ))
}

fn no_group(ctx: &mut Ctx, player: PlayerHandle) -> String {
    ctx.set_cooldown(player, "No Group", 1)
        .map_or_else(|e| e.to_string(), |()| "ok".to_string())
}

fn unnamed(ctx: &mut Ctx, player: PlayerHandle) -> String {
    ctx.add_post_effect(player, "No Effect")
        .map_or_else(|e| e.to_string(), |()| "ok".to_string())
}

fn misprint(ctx: &mut Ctx, player: PlayerHandle) -> String {
    let said = [
        ctx.set_waypoint(player, Some(0x100_0000), "bowtie"),
        ctx.set_waypoint(player, None, "No Style"),
    ];
    let said: Vec<String> = said
        .into_iter()
        .map(|r| r.map_or_else(|e| e.to_string(), |()| "ok".to_string()))
        .collect();
    said.join("; ")
}
