//! What `vanilla::progress` knows, as the screen a client is sent.

use crate::model::item::ItemTable;
use crate::model::{
    AdvancementCriteria, AdvancementDisplay, AdvancementFrame, AdvancementNode, AdvancementScreen,
};
use crate::vanilla::progress::catalogue::{AdvIdx, Frame};
use crate::vanilla::progress::player::ProgressEntry;
use crate::vanilla::progress::{Catalogue, Update};
use serde_json::Value;

/// The change set for a client. An advancement whose icon is no item of the data has no
/// display, so that the client does not show it.
pub(super) fn screen(
    catalogue: &Catalogue,
    items: &ItemTable,
    update: Update,
) -> AdvancementScreen {
    let name = |a: AdvIdx| {
        let a = catalogue.advancement(a);
        a.map(|a| a.id.as_str().to_owned())
    };
    AdvancementScreen {
        reset: update.reset,
        added: update
            .added
            .iter()
            .filter_map(|&a| node(catalogue, items, a))
            .collect(),
        removed: update.removed.into_iter().filter_map(name).collect(),
        progress: update
            .progress
            .iter()
            .filter_map(|entry| criteria(catalogue, entry))
            .collect(),
    }
}

fn criteria(catalogue: &Catalogue, entry: &ProgressEntry) -> Option<AdvancementCriteria> {
    let advancement = catalogue.advancement(entry.advancement)?;
    let criteria = entry.criteria.iter().filter_map(|&(c, at)| {
        let millis = at.map(|t| t.epoch_seconds.saturating_mul(1000));
        Some((catalogue.criterion(c)?.name.to_string(), millis))
    });
    Some(AdvancementCriteria {
        id: advancement.id.as_str().to_owned(),
        criteria: criteria.collect(),
    })
}

fn node(catalogue: &Catalogue, items: &ItemTable, a: AdvIdx) -> Option<AdvancementNode> {
    let advancement = catalogue.advancement(a)?;
    let parent = advancement.parent.and_then(|p| catalogue.advancement(p));
    let requirements = advancement.requirements.iter().map(|group| {
        let names = group.iter().filter_map(|&c| catalogue.criterion(c));
        names.map(|c| c.name.to_string()).collect()
    });
    let display = advancement.display.as_ref().and_then(|d| {
        let item = items.get(d.icon.get("id").and_then(Value::as_str)?)?;
        let count = d.icon.get("count").and_then(Value::as_u64);
        Some(AdvancementDisplay {
            title: d.title.clone(),
            description: d.description.clone(),
            icon: (
                item.id,
                count.and_then(|c| u8::try_from(c).ok()).unwrap_or(1),
            ),
            frame: match d.frame {
                Frame::Task => AdvancementFrame::Task,
                Frame::Challenge => AdvancementFrame::Challenge,
                Frame::Goal => AdvancementFrame::Goal,
            },
            background: d.background.as_ref().map(|b| b.as_str().to_owned()),
            show_toast: d.show_toast,
            hidden: d.hidden,
        })
    });
    Some(AdvancementNode {
        id: advancement.id.as_str().to_owned(),
        parent: parent.map(|p| p.id.as_str().to_owned()),
        display,
        requirements: requirements.collect(),
        position: advancement.position,
    })
}
