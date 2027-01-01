//! `/access <what>` changes the access lists and `/lists` tells what they hold.
#![no_std]

use orewyn::access::Ban;
use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Access;

#[orewyn::handlers]
impl Access {
    #[orewyn::command("access <line:text>")]
    fn access(&mut self, ctx: &mut Ctx, cmd: &Command, line: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        match change(ctx, line) {
            Ok(()) => ctx.tell(player, "done")?,
            Err(e) => ctx.tell(player, e.message())?,
        }
        Ok(())
    }

    #[orewyn::command("address <name:word>")]
    fn address(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let address = ctx.player_address(name)?.unwrap_or_default();
        ctx.tell(player, &format!("address: {address}"))?;
        Ok(())
    }

    #[orewyn::command("lists")]
    fn lists(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let player = cmd.player()?;
        for line in lists(ctx)? {
            ctx.tell(player, &line)?;
        }
        Ok(())
    }
}

/// One change: a word, the name or address, and for a ban the reason.
fn change(ctx: &mut Ctx, line: &str) -> Result<(), Error> {
    let mut words = line.splitn(3, ' ');
    let what = words.next().unwrap_or_default();
    let name = words.next().unwrap_or_default();
    let how = Ban {
        reason: words.next().unwrap_or_default(),
        ..Ban::default()
    };
    match what {
        "promote" | "exile" | "allow" => {
            let Some(id) = ctx.find_listed_player(name)? else {
                return Err(Error::new("unknown"));
            };
            match what {
                "promote" => ctx.add_operator(id, name, None),
                "exile" => ctx.add_ban(id, name, &how),
                _ => ctx.add_to_whitelist(id, name),
            }
        }
        "demote" => ctx.remove_operator(name),
        "forgive" => ctx.remove_ban(name),
        "disallow" => ctx.remove_from_whitelist(name),
        "exile-ip" => ctx.add_address_ban(name, &how),
        "forgive-ip" => ctx.remove_address_ban(name),
        "on" => ctx.set_whitelist(true),
        "off" => ctx.set_whitelist(false),
        "reload" => ctx.reload_whitelist(),
        _ => Err(Error::new("no such change")),
    }
}

fn lists(ctx: &Ctx) -> Result<[String; 5], Error> {
    let operators: Vec<String> = (ctx.operators()?.iter())
        .map(|o| format!("{} {}", o.name, o.level))
        .collect();
    let bans: Vec<String> = (ctx.banned_players()?.iter())
        .map(|b| format!("{} {} by {}", b.name, b.reason, b.source))
        .collect();
    let addresses: Vec<String> = (ctx.banned_addresses()?.iter())
        .map(|b| format!("{} {}", b.address, b.reason))
        .collect();
    let listed: Vec<String> = ctx.whitelist()?.into_iter().map(|p| p.name).collect();
    Ok([
        format!("operators: {}", operators.join(", ")),
        format!("bans: {}", bans.join(", ")),
        format!("addresses: {}", addresses.join(", ")),
        format!("whitelist: {}", listed.join(", ")),
        format!("enforced: {}", ctx.whitelist_on()?),
    ])
}
