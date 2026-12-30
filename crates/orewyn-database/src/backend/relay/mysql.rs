use std::sync::Arc;
use std::time::Duration;

use sqlx::mysql::MySqlConnectOptions;

use orewyn_model::clock::Clock;

use super::Relay;
use super::connect::{Address, Server};
use crate::error::Error;

const FILE: &str = "mysql.sock";

/// The options that lead through a relay to the server of `options`.
pub(in super::super) fn mysql(
    options: MySqlConnectOptions,
    timeout: Duration,
    clock: &Arc<dyn Clock>,
) -> Result<(MySqlConnectOptions, Option<Relay>), Error> {
    let address = match options.get_socket() {
        Some(path) => Address::Unix(path.clone()),
        None => Address::tcp(options.get_host(), options.get_port()),
    };
    let relay = Relay::open(Server::MySql(address), FILE, timeout, Arc::clone(clock))?;
    // The host stays as it is: the driver verifies the certificate with it.
    Ok((options.socket(relay.socket(FILE)), Some(relay)))
}
