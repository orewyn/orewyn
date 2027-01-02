//! What a simulated player does when the script says so.

use crate::tools::testclient::TestClient;
use crate::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};

use crate::tools::harness::client::Shared;
use crate::tools::harness::describe::ItemNames;
use crate::tools::harness::look::{Look, Pending};
use crate::tools::harness::scenario::Action;

/// Does what one step of the script says. A block to observe waits until the player has it.
/// `step` numbers a block change, which the instance acknowledges. `shared` names the entity
/// types and the effects.
pub async fn act(
    client: &mut TestClient,
    step: u64,
    action: Action,
    pending: &mut Vec<Pending>,
    shared: &Shared,
) -> Result<(), String> {
    let sequence = i32::try_from(step).unwrap_or(i32::MAX);
    let dig = PlayerActionKind::StartDestroyBlock;
    let finish = PlayerActionKind::StopDestroyBlock;
    let done = match action {
        Action::MoveTo(x, y, z) => client.move_to(x, y, z).await,
        Action::Look(yaw, pitch) => client.look(yaw, pitch).await,
        Action::Sprint(on) => client.sprint(on).await,
        Action::Sneak(on) => client.sneak(on).await,
        Action::Command(line) => client.command(&line).await,
        Action::ClickMenu(slot) => client.click_menu(slot, 0).await,
        Action::TypeInMenu(text) => client.type_in_menu(&text).await,
        Action::CloseMenu => client.close_menu().await,
        Action::ClickButton(button) => client.click_menu_button(button).await,
        Action::SetBeacon(primary, secondary) => {
            let primary = effect(&shared.effects, &primary)?;
            let secondary = secondary.map(|s| effect(&shared.effects, &s)).transpose()?;
            client.set_beacon(Some(primary), secondary).await
        }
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
        Action::ReleaseItem => client.release_use_item(sequence).await,
        Action::Swing => client.swing().await,
        Action::StartDig(x, y, z) => client.dig(dig, [x, y, z], BlockFace::Up, sequence).await,
        Action::FinishDig(x, y, z) => client.dig(finish, [x, y, z], BlockFace::Up, sequence).await,
        Action::Use(x, y, z, face) => client.use_item_on([x, y, z], face, sequence).await,
        Action::UseEntity(kind) => return use_entity(client, &shared.kinds, step, &kind).await,
        // The player's task and the step loop do these.
        Action::Leave | Action::Join => Ok(()),
        Action::ObserveBlock(x, y, z) => {
            pending.push((step, (x, y, z), Look::Block));
            Ok(())
        }
        Action::ObserveBlockEntity(x, y, z) => {
            pending.push((step, (x, y, z), Look::Entity));
            Ok(())
        }
    };
    done.map_err(|e| e.to_string())
}

/// The ID of the effect `name`.
fn effect(effects: &ItemNames, name: &str) -> Result<i32, String> {
    id_of(effects, name).ok_or_else(|| format!("SetBeacon: `{name}` is no effect"))
}

/// The ID that a registry gives `name`.
fn id_of(registry: &ItemNames, name: &str) -> Option<i32> {
    let found = registry.iter().find(|(_, n)| *n == name);
    found.map(|(id, _)| *id)
}

/// Uses the nearest entity of the type `kind` that the client shows. It does not wait for one:
/// the player has everything of the steps before, so a later use would depend on the machine.
async fn use_entity(
    client: &mut TestClient,
    kinds: &ItemNames,
    step: u64,
    kind: &str,
) -> Result<(), String> {
    let id = id_of(kinds, kind).ok_or_else(|| format!("UseEntity: `{kind}` is no entity type"))?;
    let entity = client
        .nearest_entity_of_kind(id)
        .ok_or_else(|| format!("UseEntity at step {step}: the player sees no `{kind}`"))?;
    let used = client.use_entity(entity, InteractionHand::MainHand).await;
    used.map_err(|e| e.to_string())
}
