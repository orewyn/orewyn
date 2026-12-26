//! The rows that one write touches, inside its transaction.

use sqlx::SqliteConnection;

/// Whether `epoch` is the stored one of the key, which is 0 until a claim. An
/// older one is of an earlier holder. A newer one is of no claim, and storing it
/// would shut out every later holder.
pub(super) async fn current(
    transaction: &mut SqliteConnection,
    key: &str,
    epoch: i64,
) -> anyhow::Result<bool> {
    let stored: Option<i64> = sqlx::query_scalar("SELECT epoch FROM storage WHERE key = ?")
        .bind(key)
        .fetch_optional(transaction)
        .await?;
    Ok(stored.unwrap_or(0) == epoch)
}

/// Writes a value, which keeps the stored epoch.
pub(super) async fn store(
    transaction: &mut SqliteConnection,
    key: &str,
    epoch: i64,
    value: &[u8],
) -> anyhow::Result<()> {
    sqlx::query(
        "INSERT INTO storage (key, epoch, value) VALUES (?, ?, ?) \
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(epoch)
    .bind(value)
    .execute(transaction)
    .await?;
    Ok(())
}

/// Ends the hold on a key.
pub(super) async fn unhold(transaction: &mut SqliteConnection, key: &str) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM holders WHERE key = ?")
        .bind(key)
        .execute(transaction)
        .await?;
    Ok(())
}
