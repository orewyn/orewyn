//! A player NPC: a player entity that no client controls
//! ([ADR-0206](../../../docs/adr/ADR-0206-player-npcs.md)).

use std::sync::Arc;

use crate::model::{Equipped, Metadata, MetadataValue, Pose, Stance, Text};

/// A signed `textures` property of a game profile. A client shows the skin of
/// another player only with a signature that Mojang made.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SignedSkin {
    /// The property value, in base64.
    pub value: String,
    /// Its signature, in base64.
    pub signature: String,
}

/// The entity that an NPC appears as, and how it looks
/// ([ADR-0382](../../../docs/adr/ADR-0382-npcs-of-any-entity-kind.md)).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NpcForm {
    /// Its ID in `minecraft:entity_type`; `None` is a player.
    pub kind: Option<u16>,
    /// The extra number of its spawn: the block state of a falling block.
    pub data: i32,
    /// The `minecraft:scale` of a living entity.
    pub scale: f32,
    /// The pose it keeps.
    pub pose: Option<Pose>,
    /// The entity data that differs from the kind's defaults.
    pub metadata: Vec<Metadata>,
}

impl Default for NpcForm {
    fn default() -> Self {
        Self {
            kind: None,
            data: 0,
            scale: 1.0,
            pose: None,
            metadata: Vec::new(),
        }
    }
}

/// The indices of an entity's name, of whether it shows, and of its pose.
const CUSTOM_NAME: u8 = 2;
const CUSTOM_NAME_VISIBLE: u8 = 3;
const POSE: u8 = 6;

/// What one viewer sees in place of a player
/// ([ADR-3725](../../../docs/adr/ADR-3725-plugins-show-a-player-as-another-entity.md)).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Disguise {
    /// The entity, and how it looks. A kind of `None` is a player.
    pub form: NpcForm,
    /// Whether the kind is a living entity, which has arms, equipment and attributes.
    pub living: bool,
}

/// What an NPC looks like. A change of it spawns the NPC again.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NpcLook {
    /// The name above its head.
    pub name: String,
    /// Its skin; `None` gives a default skin.
    pub skin: Option<SignedSkin>,
    /// The bits of the visible skin layers.
    pub skin_parts: u8,
    /// Whether the name shows above its head.
    pub name_shown: bool,
    /// Whether each viewer sees it in the viewer's own skin, in place of `skin`.
    pub viewer_skin: bool,
    /// The entity it appears as.
    pub form: NpcForm,
}

impl NpcLook {
    /// The entity data of the NPC when it sneaks or not. A player carries its
    /// name in its profile, another entity in its data.
    #[must_use]
    pub fn metadata(&self, sneaking: bool) -> Vec<Metadata> {
        let form = &self.form;
        let mut values = if form.kind.is_none() {
            let stance = Stance {
                sneaking,
                ..Stance::default()
            };
            stance.metadata()
        } else {
            let pose = if sneaking {
                Pose::Crouching
            } else {
                Pose::Standing
            };
            let mut values = vec![(POSE, MetadataValue::Pose(pose))];
            if self.name_shown {
                let name = Text::plain(self.name.clone());
                values.push((CUSTOM_NAME, MetadataValue::OptionalText(name)));
                values.push((CUSTOM_NAME_VISIBLE, MetadataValue::Bool(true)));
            }
            values
        };
        let pose = form.pose.map(|p| (POSE, MetadataValue::Pose(p)));
        for (index, value) in form.metadata.iter().cloned().chain(pose) {
            values.retain(|(i, _)| *i != index);
            values.push((index, value));
        }
        values
    }
}

/// An NPC in a world.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Npc {
    /// Where its feet are.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Whether it sneaks.
    pub sneaking: bool,
    /// The slots that hold something.
    pub equipment: Vec<Equipped>,
    /// What it looks like; shared with every client that sees it.
    pub look: Arc<NpcLook>,
}
