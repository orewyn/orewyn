//! The screen changes that show a toast.

use crate::kernel::Worlds;
use crate::model::{
    AdvancementCommand, AdvancementCriteria, AdvancementDisplay, AdvancementFrame, AdvancementNode,
    AdvancementScreen, PlayerCommand,
};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_items;

/// The advancement that a toast is shown as, and taken away again.
const TOAST: &str = "orewyn:toast";
/// The longest title of a toast, in bytes.
const MAX_TITLE: usize = 256;

/// The screen changes of a toast: an advancement that appears done, and goes again.
pub(super) fn toast(
    worlds: &Worlds,
    icon: &str,
    title: &str,
    frame: &str,
) -> Result<[PlayerCommand; 2], ContractError> {
    let frame = match frame {
        "task" => AdvancementFrame::Task,
        "goal" => AdvancementFrame::Goal,
        "challenge" => AdvancementFrame::Challenge,
        _ => return Err(failed("a frame is `task`, `goal` or `challenge`")),
    };
    if title.len() > MAX_TITLE {
        return Err(failed(format!("a title is at most {MAX_TITLE} bytes")));
    }
    let items = worlds.item_data().map_err(failed)?;
    let item = host_items::kind(&items, icon)?;
    let text = |t: &str| serde_json::json!({ "text": t });
    let node = AdvancementNode {
        id: TOAST.to_owned(),
        parent: None,
        display: Some(AdvancementDisplay {
            title: text(title),
            description: text(""),
            icon: (item.id, 1),
            frame,
            background: None,
            show_toast: true,
            hidden: true,
        }),
        requirements: vec![vec![TOAST.to_owned()]],
        position: (0.0, 0.0),
    };
    let screen = |screen| PlayerCommand::Advancements(Box::new(AdvancementCommand::Screen(screen)));
    Ok([
        screen(AdvancementScreen {
            added: vec![node],
            progress: vec![AdvancementCriteria {
                id: TOAST.to_owned(),
                criteria: vec![(TOAST.to_owned(), Some(0))],
            }],
            ..AdvancementScreen::default()
        }),
        screen(AdvancementScreen {
            removed: vec![TOAST.to_owned()],
            ..AdvancementScreen::default()
        }),
    ])
}
