//! The commands of a scenario, typed over RCON at their ticks.

use std::net::SocketAddr;
use std::time::Instant;

use crate::tools::bench::error::BenchError;
use crate::tools::bench::scenario::Scenario;
use crate::tools::bench::swarm::TICK;
use crate::tools::testclient::Rcon;

/// Types each command of `scenario` when its tick has come, counted from `start`.
///
/// # Errors
///
/// Fails if RCON cannot be reached or refuses the password.
pub async fn type_commands(
    rcon: Option<(u16, &str)>,
    scenario: &Scenario,
    size: u64,
    start: Instant,
) -> Result<(), BenchError> {
    let Some((port, password)) = rcon else {
        return Ok(());
    };
    let mut rcon = Rcon::connect(SocketAddr::from(([127, 0, 0, 1], port))).await?;
    if !rcon.login(password).await? {
        return Err(BenchError::Instance("RCON refused the password".into()));
    }
    for command in &scenario.console {
        tokio::time::sleep_until((start + TICK * command.at).into()).await;
        for line in command.lines(size) {
            rcon.command(&line).await?;
        }
    }
    Ok(())
}
