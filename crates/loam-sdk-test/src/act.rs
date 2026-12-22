//! What a simulated player does when the script says so.

use loam_protocol::generated::types::{BlockFace, PlayerActionKind};
use loam_testclient::{ClientError, TestClient};

use crate::scenario::Action;

/// Sends what `action` needs. `step` numbers the block change, which the instance acknowledges.
/// [`Action::ObserveBlock`] sends nothing: the caller waits for the chunk.
pub async fn act(client: &mut TestClient, step: u64, action: &Action) -> Result<(), ClientError> {
    let sequence = i32::try_from(step).unwrap_or(i32::MAX);
    match *action {
        Action::MoveTo(x, y, z) => client.move_to(x, y, z).await,
        Action::Look(yaw, pitch) => client.look(yaw, pitch).await,
        Action::ClickMenu(slot) => client.click_menu(slot, 0).await,
        Action::CloseMenu => client.close_menu().await,
        Action::Swing => client.swing().await,
        Action::Dig(x, y, z) => {
            for kind in [
                PlayerActionKind::StartDestroyBlock,
                PlayerActionKind::StopDestroyBlock,
            ] {
                client.dig(kind, [x, y, z], BlockFace::Up, sequence).await?;
            }
            Ok(())
        }
        Action::Use(x, y, z, face) => client.use_item_on([x, y, z], face, sequence).await,
        Action::ObserveBlock(..) => Ok(()),
    }
}
