//! `RuinedPortalPiece`: one template, weathered by processors, and then the netherrack, magma,
//! vines and leaves around it.

mod growth;

use std::rc::Rc;

use orewyn_shared::world::{Compound, Tag};
use serde_json::{Value, json};

use super::{TemplatePiece, TemplateType, pivoted_box};
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};
use crate::vanilla::worldgen::structure::{BBox, Mirror, Pos, Rotation};

/// `RuinedPortalPiece.Properties`: what the setup and the place make of a portal.
#[derive(Clone, Copy, Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "vanilla's saved record of five flags and a number"
)]
pub(crate) struct Properties {
    pub(crate) cold: bool,
    pub(crate) mossiness: f32,
    pub(crate) air_pocket: bool,
    pub(crate) overgrown: bool,
    pub(crate) vines: bool,
    pub(crate) replace_with_blackstone: bool,
}

/// What the piece of a ruined portal is made of.
#[derive(Clone, Debug)]
pub(crate) struct Portal {
    /// Where the template goes, at the chunk's low corner.
    pub(crate) origin: Pos,
    /// The template's name in `ruined_portal`, such as `portal_1`.
    pub(crate) name: String,
    pub(crate) rotation: Rotation,
    /// `FRONT_BACK` or none.
    pub(crate) mirror: Mirror,
    /// What the template turns about.
    pub(crate) pivot: Pos,
    /// `RuinedPortalPiece.VerticalPlacement`, by its saved name.
    pub(crate) placement: &'static str,
    pub(crate) properties: Properties,
}

#[derive(Debug)]
struct RuinedPortal {
    pivot: Pos,
    placement: &'static str,
    properties: Properties,
}

/// The piece of `portal`, whose template has `size`.
pub(crate) fn piece(portal: Portal, size: Pos) -> Rc<dyn StructurePiece> {
    let Portal {
        origin,
        name,
        rotation,
        mirror,
        pivot,
        placement,
        properties,
    } = portal;
    let ignore: &[&str] = if properties.air_pocket {
        &["minecraft:structure_block"]
    } else {
        &["minecraft:structure_block", "minecraft:air"]
    };
    Rc::new(TemplatePiece {
        folder: "ruined_portal",
        name,
        position: origin,
        rotation,
        mirror,
        ignore,
        depth: 0,
        bbox: pivoted_box(origin, size, mirror, rotation, pivot),
        kind: Rc::new(RuinedPortal {
            pivot,
            placement,
            properties,
        }),
    })
}

fn rule(input: &Value, output: &str) -> Value {
    json!({
        "input_predicate": input,
        "location_predicate": {"predicate_type": "minecraft:always_true"},
        "output_state": {"Name": output},
    })
}

fn chance(block: &str, probability: f32, output: &str) -> Value {
    let input = json!({
        "predicate_type": "minecraft:random_block_match",
        "block": block,
        "probability": probability,
    });
    rule(&input, output)
}

impl RuinedPortal {
    /// `makeSettings`'s rules: gold goes missing, lava hardens and netherrack smoulders.
    fn rules(&self) -> Vec<Value> {
        let lava = json!({"predicate_type": "minecraft:block_match", "block": "minecraft:lava"});
        let lava = if self.placement == "on_ocean_floor" {
            rule(&lava, "minecraft:magma_block")
        } else if self.properties.cold {
            rule(&lava, "minecraft:netherrack")
        } else {
            chance("minecraft:lava", 0.2, "minecraft:magma_block")
        };
        let mut rules = vec![chance("minecraft:gold_block", 0.3, "minecraft:air"), lava];
        if !self.properties.cold {
            rules.push(chance(
                "minecraft:netherrack",
                0.07,
                "minecraft:magma_block",
            ));
        }
        rules
    }
}

impl TemplateType for RuinedPortal {
    fn id(&self) -> &'static str {
        "minecraft:rupo"
    }

    fn save(&self, piece: &TemplatePiece, data: &mut Compound) {
        let p = self.properties;
        let flag = |v: bool| Tag::Byte(i8::from(v));
        let properties: Compound = [
            ("cold", flag(p.cold)),
            ("mossiness", Tag::Float(p.mossiness)),
            ("air_pocket", flag(p.air_pocket)),
            ("overgrown", flag(p.overgrown)),
            ("vines", flag(p.vines)),
            ("replace_with_blackstone", flag(p.replace_with_blackstone)),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect();
        let text = |v: &str| Tag::String(v.to_owned());
        for (key, value) in [
            (
                "Template",
                text(&format!("minecraft:ruined_portal/{}", piece.name)),
            ),
            ("Rotation", text(piece.rotation.saved_name())),
            ("Mirror", text(piece.mirror.saved_name())),
            ("VerticalPlacement", text(self.placement)),
            ("Properties", Tag::Compound(properties)),
        ] {
            data.insert(key.to_owned(), value);
        }
    }

    fn pivot(&self) -> Pos {
        self.pivot
    }

    fn processors(&self) -> Option<Value> {
        let mut list = vec![
            json!({"processor_type": "minecraft:rule", "rules": self.rules()}),
            json!({"processor_type": "minecraft:block_age", "mossiness": self.properties.mossiness}),
            json!({
                "processor_type": "minecraft:protected_blocks",
                "value": "#minecraft:features_cannot_replace",
            }),
            json!({"processor_type": "minecraft:lava_submerged_block"}),
        ];
        if self.properties.replace_with_blackstone {
            list.push(json!({"processor_type": "minecraft:blackstone_replace"}));
        }
        Some(json!({ "processors": list }))
    }

    /// The chunk that holds the centre of the box places all of it.
    fn target(&self, _: &mut Ctx<'_>, site: &Site, piece: &TemplatePiece) -> Option<(Pos, BBox)> {
        let b = piece.bbox;
        let centre = [0, 1, 2].map(|a| b.min[a] + (b.max[a] - b.min[a] + 1) / 2);
        let area = site.chunk_box;
        let whole = BBox {
            min: [0, 1, 2].map(|a| area.min[a].min(b.min[a])),
            max: [0, 1, 2].map(|a| area.max[a].max(b.max[a])),
        };
        area.contains(centre).then_some((piece.position, whole))
    }

    fn marker(&self, _: &mut Ctx<'_>, _: &Site, _: &TemplatePiece, _: &str, _: Pos) {}

    fn after(&self, ctx: &mut Ctx<'_>, _: &Site, piece: &TemplatePiece, _: Pos) {
        growth::Growth::new(ctx, piece.bbox, self.placement, self.properties).run();
    }
}
