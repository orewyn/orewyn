//! `store-cookie`, `transfer` and `send-to-instance`.

use crate::kernel::ClientOp;
use crate::model::{MAX_COOKIE, PlayerCommand, Travel};
use crate::plugin::contracts::ContractError;

use super::{failed, identifier};

/// The longest host name of a DNS name.
const MAX_HOST: usize = 253;
/// The longest instance name.
const MAX_INSTANCE: usize = 63;

fn show(travel: Travel) -> ClientOp {
    ClientOp::Show(PlayerCommand::Travel(travel))
}

pub(super) fn store_cookie(key: &str, data: &[u8]) -> Result<ClientOp, ContractError> {
    identifier(key)?;
    if data.len() > MAX_COOKIE {
        return Err(failed(format!(
            "a cookie is at most {MAX_COOKIE} bytes, not {}",
            data.len()
        )));
    }
    Ok(show(Travel::StoreCookie {
        key: key.to_owned(),
        data: data.to_vec(),
    }))
}

pub(super) fn transfer(host: &str, port: u32) -> Result<ClientOp, ContractError> {
    if host.is_empty() || host.len() > MAX_HOST || !host.chars().all(|c| c.is_ascii_graphic()) {
        return Err(failed(format!("`{host}` is not a host name or an address")));
    }
    let port = u16::try_from(port)
        .ok()
        .filter(|p| *p != 0)
        .ok_or_else(|| failed(format!("{port} is not a port")))?;
    Ok(show(Travel::Transfer {
        host: host.to_owned(),
        port,
    }))
}

/// The proxy knows the names of the cluster; this refuses what can be none.
pub(super) fn switch(instance: &str) -> Result<ClientOp, ContractError> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    if instance.is_empty() || instance.len() > MAX_INSTANCE || !instance.chars().all(allowed) {
        return Err(failed(format!("`{instance}` is not an instance name")));
    }
    Ok(show(Travel::Switch {
        instance: instance.to_owned(),
    }))
}
