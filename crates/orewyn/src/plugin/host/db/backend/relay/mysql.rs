use std::time::Duration;

use sqlx::mysql::MySqlConnectOptions;

use super::Relay;
use super::connect::{Address, Server};
use crate::plugin::host::db::error::Error;

const FILE: &str = "mysql.sock";

/// The options that lead through a relay to the server of `options`.
pub(in super::super) fn mysql(
    options: MySqlConnectOptions,
    timeout: Duration,
) -> Result<(MySqlConnectOptions, Option<Relay>), Error> {
    let address = match options.get_socket() {
        Some(path) => Address::Unix(path.clone()),
        None => Address::tcp(options.get_host(), options.get_port()),
    };
    let relay = Relay::open(Server::MySql(address), FILE, timeout)?;
    // The host stays as it is: the driver verifies the certificate with it.
    Ok((options.socket(relay.socket(FILE)), Some(relay)))
}
