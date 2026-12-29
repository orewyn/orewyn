//! Where there are no Unix sockets, for which Orewyn is built for development
//! only: the drivers connect by themselves, without a limit.

use std::time::Duration;

use sqlx::mysql::MySqlConnectOptions;
use sqlx::postgres::PgConnectOptions;

use crate::plugin::host::db::error::Error;

/// There is none.
pub(crate) enum Relay {}

impl Relay {
    pub(super) fn explain(&self, _: Error) -> Error {
        match *self {}
    }
}

pub(super) fn mysql(
    options: MySqlConnectOptions,
    _: Duration,
) -> Result<(MySqlConnectOptions, Option<Relay>), Error> {
    Ok((options, None))
}

pub(super) fn postgres(
    options: PgConnectOptions,
    _: Duration,
) -> Result<(PgConnectOptions, Option<Relay>), Error> {
    Ok((options, None))
}
