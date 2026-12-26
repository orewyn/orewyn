//! `MySQL` and `MariaDB` go on with a statement whose client gave up, and it
//! keeps its connection. The host then kills the connection from another one.

use std::sync::Arc;
use std::time::Duration;

use sqlx::mysql::MySqlConnectOptions;
use sqlx::{AssertSqlSafe, Connection as _, MySqlConnection, Row as _};
use tokio::runtime::Handle;

use crate::plugin::host::db::error::Error;

/// Kills the connection on the server when dropped, unless disarmed. A dropped
/// future is the only sign that the host gave up.
pub(crate) struct Abandon {
    target: Option<(Arc<MySqlConnectOptions>, u64)>,
    timeout: Duration,
}

impl Abandon {
    /// Watches `conn`, a connection made with `options`. `timeout` bounds the
    /// kill itself.
    pub(crate) async fn watch(
        conn: &mut MySqlConnection,
        options: Arc<MySqlConnectOptions>,
        timeout: Duration,
    ) -> Result<Self, Error> {
        // ponytail: one more round trip for each batch; keep the ID with the
        // connection when sqlx can hold one.
        let row = sqlx::query("SELECT CONNECTION_ID()")
            .fetch_one(conn)
            .await?;
        let id = row.try_get_unchecked(0)?;
        Ok(Self {
            target: Some((options, id)),
            timeout,
        })
    }

    /// The statements ended, so there is nothing to kill.
    pub(crate) fn disarm(mut self) {
        self.target = None;
    }
}

impl Drop for Abandon {
    fn drop(&mut self) {
        let Some((options, id)) = self.target.take() else {
            return;
        };
        let timeout = self.timeout;
        // No runtime means the instance stops, and its sockets with it.
        let Ok(runtime) = Handle::try_current() else {
            return;
        };
        runtime.spawn(async move {
            let done = tokio::time::timeout(timeout, kill(&options, id)).await;
            if !matches!(done, Ok(Ok(()))) {
                tracing::warn!(
                    db.system.name = "mysql",
                    "the host could not end an abandoned database connection"
                );
            }
        });
    }
}

/// A connection of its own: the pool can be full of the ones to kill. A user
/// may always kill their own connections.
async fn kill(options: &MySqlConnectOptions, id: u64) -> Result<(), sqlx::Error> {
    let mut conn = MySqlConnection::connect_with(options).await?;
    sqlx::raw_sql(AssertSqlSafe(format!("KILL CONNECTION {id}")))
        .execute(&mut conn)
        .await?;
    conn.close().await
}
