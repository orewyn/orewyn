//! The host contracts `host:access/read` and `host:access/write`: the operators, the bans
//! and the whitelist
//! ([ADR-3415](../../../../docs/adr/ADR-3415-plugins-change-the-access-lists.md)).

use uuid::Uuid;

use crate::kernel::{Lists, Sender, Worlds};
use crate::model::access::{Access, parse_iso_time};
use crate::model::{
    BanEdit, IpBanEdit, ListCall, ManagementCall, OperatorEdit, PlayerRef, Setting,
};
use crate::plugin::contracts::{ContractError, Value};
use crate::plugin::host::host_api::{bad, failed};

/// Answers one call.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let lists = worlds.access().map_err(failed)?;
    let change = match (function, args) {
        ("reload-whitelist", []) => {
            tracing::info!(
                plugin.id = by.plugin,
                minecraft.access_list = "allowlist",
                "a plugin reloads an access list"
            );
            let reloaded = lists.access.reload_whitelist();
            return reloaded
                .map(|()| Value::Unit)
                .map_err(|e| failed(e.to_string()));
        }
        ("op" | "deop" | "ban" | "pardon" | "ban-ip" | "pardon-ip", args) => {
            moderation(by.plugin, function, args)?
        }
        ("whitelist-add" | "whitelist-remove" | "set-whitelist", args) => allow(function, args)?,
        ("address", [Value::Str(name)]) => {
            let address = worlds.address_of(name).map(|a| a.to_string());
            let address = address.unwrap_or_default();
            return Ok(Value::Str(address));
        }
        _ => return read(&lists, function, args),
    };
    let queued = worlds.change_access(by, change);
    queued.map(|()| Value::Unit).map_err(failed)
}

fn read(lists: &Lists, function: &str, args: &[Value]) -> Result<Value, ContractError> {
    let access: &Access = &lists.access;
    let fields: Vec<String> = match (function, args) {
        ("operators", []) => access
            .edit_operators(ListCall::Get)
            .into_iter()
            .flat_map(|o| {
                let (level, bypasses) = (o.permission_level, o.bypasses_player_limit);
                let (id, name) = (o.player.id.to_string(), o.player.name);
                [id, name, level.to_string(), bypasses.to_string()]
            })
            .collect(),
        ("bans", []) => access
            .edit_bans(ListCall::Get)
            .into_iter()
            .flat_map(|b| {
                let expires = b.expires.unwrap_or_default();
                let (id, name) = (b.player.id.to_string(), b.player.name);
                [id, name, b.reason, b.source, expires]
            })
            .collect(),
        ("ip-bans", []) => access
            .edit_ip_bans(ListCall::Get)
            .into_iter()
            .flat_map(|b| {
                let expires = b.expires.unwrap_or_default();
                [b.ip.to_string(), b.reason, b.source, expires]
            })
            .collect(),
        ("whitelist", []) => access
            .edit_allowlist(ListCall::Get)
            .into_iter()
            .flat_map(|p| [p.id.to_string(), p.name])
            .collect(),
        ("whitelist-on", []) => return Ok(Value::Bool(access.live().use_allowlist())),
        ("find", [Value::Str(name)]) => return Ok(Value::Str(find(lists, name))),
        (f, _) => return Err(bad(f)),
    };
    // A NUL inside a field would move every field after it.
    let fields: Vec<String> = fields.into_iter().map(|f| f.replace('\0', "")).collect();
    Ok(Value::Str(fields.join("\0")))
}

fn find(lists: &Lists, name: &str) -> String {
    let listed = lists.access.known(None, Some(name)).map(|p| p.id);
    let offline = lists.offline_id.filter(|_| checked_name(name).is_ok());
    let id = listed.or_else(|| offline.map(|id| id(name)));
    id.map(|id| id.to_string()).unwrap_or_default()
}

fn moderation(
    plugin: &str,
    function: &str,
    args: &[Value],
) -> Result<ManagementCall, ContractError> {
    use Value::{Str, U32};
    Ok(match (function, args) {
        ("op", [Str(id), Str(name), U32(level)]) => {
            let level = u8::try_from(*level).ok().filter(|l| *l <= 4);
            let level = level.ok_or_else(|| failed("an operator level is 0 to 4"))?;
            ManagementCall::Operators(ListCall::Add(vec![OperatorEdit {
                player: player(id, name)?,
                permission_level: (level > 0).then_some(level),
                bypasses_player_limit: None,
            }]))
        }
        ("deop", [Str(name)]) => ManagementCall::Operators(ListCall::Remove(vec![named(name)?])),
        ("ban", [Str(id), Str(name), Str(reason), Str(source), Str(expires)]) => {
            ManagementCall::Bans(ListCall::Add(vec![BanEdit {
                player: player(id, name)?,
                reason: given(reason),
                source: given(source).or_else(|| Some(plugin.to_owned())),
                expires: instant(expires)?,
            }]))
        }
        ("pardon", [Str(name)]) => ManagementCall::Bans(ListCall::Remove(vec![named(name)?])),
        ("ban-ip", [Str(target), Str(reason), Str(source), Str(expires)]) => {
            let address = target.parse::<std::net::IpAddr>().is_ok();
            ManagementCall::IpBans(ListCall::Add(vec![IpBanEdit {
                ip: address.then(|| target.clone()),
                player: if address { None } else { Some(named(target)?) },
                reason: given(reason),
                source: given(source).or_else(|| Some(plugin.to_owned())),
                expires: instant(expires)?,
            }]))
        }
        ("pardon-ip", [Str(address)]) => {
            if address.parse::<std::net::IpAddr>().is_err() {
                return Err(failed("that is not an address"));
            }
            ManagementCall::IpBans(ListCall::Remove(vec![address.clone()]))
        }
        (f, _) => return Err(bad(f)),
    })
}

fn allow(function: &str, args: &[Value]) -> Result<ManagementCall, ContractError> {
    Ok(match (function, args) {
        ("whitelist-add", [Value::Str(id), Value::Str(name)]) => {
            ManagementCall::Allowlist(ListCall::Add(vec![player(id, name)?]))
        }
        ("whitelist-remove", [Value::Str(name)]) => {
            ManagementCall::Allowlist(ListCall::Remove(vec![named(name)?]))
        }
        ("set-whitelist", [Value::Bool(on)]) => {
            ManagementCall::SetSetting(Setting::UseAllowlist(*on))
        }
        (f, _) => return Err(bad(f)),
    })
}

fn given(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

/// A name goes into the vanilla files and into messages, so it is checked here.
fn checked_name(name: &str) -> Result<(), ContractError> {
    let fits = !name.is_empty() && name.len() <= 16 && !name.starts_with('@');
    if fits && !name.chars().any(char::is_control) {
        Ok(())
    } else {
        Err(failed("that is not the name of a player"))
    }
}

fn named(name: &str) -> Result<PlayerRef, ContractError> {
    checked_name(name)?;
    Ok(PlayerRef {
        id: None,
        name: Some(name.to_owned()),
    })
}

fn player(id: &str, name: &str) -> Result<PlayerRef, ContractError> {
    let id = Uuid::parse_str(id).map_err(|e| failed(format!("that is not a UUID: {e}")))?;
    Ok(PlayerRef {
        id: Some(id),
        ..named(name)?
    })
}

/// `None` for never. A wrong instant is refused, so that a ban never lasts for ever by
/// mistake.
fn instant(expires: &str) -> Result<Option<String>, ContractError> {
    let expires = given(expires);
    if expires
        .as_deref()
        .is_some_and(|e| parse_iso_time(e).is_none())
    {
        return Err(failed("that is not an instant in ISO 8601"));
    }
    Ok(expires)
}
