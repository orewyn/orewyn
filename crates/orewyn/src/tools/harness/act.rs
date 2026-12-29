//! What a simulated player does when the script says so.

use crate::tools::testclient::TestClient;
use crate::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};

use crate::tools::harness::client::Pending;
use crate::tools::harness::describe::ItemNames;
use crate::tools::harness::scenario::Action;

/// Does what one step of the script says. A block to observe waits until the player has it.
/// `step` numbers a block change, which the instance acknowledges. `kinds` names the entity
/// types.
pub async fn act(
    client: &mut TestClient,
    step: u64,
    action: Action,
    pending: &mut Vec<Pending>,
    kinds: &ItemNames,
) -> Result<(), String> {
    let sequence = i32::try_from(step).unwrap_or(i32::MAX);
    let dig = PlayerActionKind::StartDestroyBlock;
    let finish = PlayerActionKind::StopDestroyBlock;
    let done = match action {
        Action::MoveTo(x, y, z) => client.move_to(x, y, z).await,
        Action::Look(yaw, pitch) => client.look(yaw, pitch).await,
        Action::Sprint(on) => client.sprint(on).await,
        Action::Command(line) => client.command(&line).await,
        Action::ClickMenu(slot) => client.click_menu(slot, 0).await,
        Action::TypeInMenu(text) => client.type_in_menu(&text).await,
        Action::CloseMenu => client.close_menu().await,
        Action::ClickDialog(button, typed) => {
            let typed: Vec<(&str, &str)> = typed
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            client.click_dialog(button, &typed).await
        }
        Action::ClickMessage => match client.message_click() {
            Ok(click) => client.send_packet(&click).await,
            Err(e) => Err(e),
        },
        Action::TypeSign(lines) => client.type_sign(&lines).await,
        Action::UseItem(yaw, pitch) => {
            let hand = InteractionHand::MainHand;
            client.use_item(hand, (yaw, pitch), sequence).await
        }
        Action::Swing => client.swing().await,
        Action::StartDig(x, y, z) => client.dig(dig, [x, y, z], BlockFace::Up, sequence).await,
        Action::FinishDig(x, y, z) => client.dig(finish, [x, y, z], BlockFace::Up, sequence).await,
        Action::Use(x, y, z, face) => client.use_item_on([x, y, z], face, sequence).await,
        Action::UseEntity(kind) => return use_entity(client, kinds, step, &kind).await,
        // The player's task and the step loop do these.
        Action::Leave | Action::Join => Ok(()),
        Action::ObserveBlock(x, y, z) => {
            pending.push((step, (x, y, z)));
            Ok(())
        }
    };
    done.map_err(|e| e.to_string())
}

/// Uses the nearest entity of the type `kind` that the client shows. It does not wait for one:
/// the player has everything of the steps before, so a later use would depend on the machine.
async fn use_entity(
    client: &mut TestClient,
    kinds: &ItemNames,
    step: u64,
    kind: &str,
) -> Result<(), String> {
    let id = kinds
        .iter()
        .find(|(_, name)| *name == kind)
        .map(|(id, _)| *id);
    let id = id.ok_or_else(|| format!("UseEntity: `{kind}` is no entity type"))?;
    let entity = client
        .nearest_entity_of_kind(id)
        .ok_or_else(|| format!("UseEntity at step {step}: the player sees no `{kind}`"))?;
    let used = client.use_entity(entity, InteractionHand::MainHand).await;
    used.map_err(|e| e.to_string())
}
