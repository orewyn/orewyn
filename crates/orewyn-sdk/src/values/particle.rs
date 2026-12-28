//! Particle options, as `particle` takes them: `dust{color:[1.0,0.0,0.0],scale:1.0}`.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use super::split::{bracketed, namespaced};
use crate::ctx::Ctx;
use crate::error::Error;
use crate::items::Item;
use crate::particles::{Data, Destination, Particle};
use crate::text::Rgb;
use crate::vec3::Vec3;
use crate::{BlockPos, Uuid};

fn bad(text: &str) -> Error {
    Error::new(alloc::format!("not a particle that can be read: {text}"))
}

fn float(value: &Tag) -> Option<f32> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "the client's own type"
    )]
    match value {
        Tag::Float(v) => Some(*v),
        Tag::Double(v) => Some(*v as f32),
        Tag::Int(v) => Some(*v as f32),
        Tag::Byte(v) => Some(f32::from(*v)),
        _ => None,
    }
}

fn whole(c: &Compound, key: &str) -> Option<u32> {
    match c.get(key) {
        Some(Tag::Int(v)) => u32::try_from(*v).ok(),
        _ => None,
    }
}

fn byte(part: f32) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to a byte"
    )]
    {
        (part.clamp(0.0, 1.0) * 255.0) as u8
    }
}

/// A colour as vanilla writes it: a packed number, or a list of parts of 0 to 1. The second
/// value is the opacity, `opaque` unless the colour says.
fn color(value: Option<&Tag>) -> Option<(Rgb, u8)> {
    match value? {
        Tag::Int(packed) => {
            let [a, r, g, b] = packed.to_be_bytes();
            Some((Rgb(r, g, b), a))
        }
        Tag::List(parts) => {
            let mut parts = parts.iter().map(float);
            let mut next = || parts.next().flatten().map(byte);
            let rgb = Rgb(next()?, next()?, next()?);
            Some((rgb, next().unwrap_or(u8::MAX)))
        }
        _ => None,
    }
}

/// The `N` whole numbers of an int array or a list.
fn ints<const N: usize>(value: &Tag) -> Option<[i32; N]> {
    let parts: Vec<i32> = match value {
        Tag::IntArray(parts) => parts.clone(),
        Tag::List(parts) => parts
            .iter()
            .map(|p| match p {
                Tag::Int(v) => Some(*v),
                _ => None,
            })
            .collect::<Option<_>>()?,
        _ => return None,
    };
    parts.try_into().ok()
}

/// `{destination:{type:"block",pos:[x,y,z]},arrival_in_ticks:n}`, or the destination
/// `{type:"entity",source_entity:[I;a,b,c,d],y_offset:f}`.
fn vibration(c: &Compound) -> Option<Data> {
    let Some(Tag::Compound(to)) = c.get("destination") else {
        return None;
    };
    let Some(Tag::String(kind)) = to.get("type") else {
        return None;
    };
    let destination = match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "block" => {
            let [x, y, z] = ints(to.get("pos")?)?;
            Destination::Block(BlockPos::new(x, y, z))
        }
        "entity" => {
            let parts: [i32; 4] = ints(to.get("source_entity")?)?;
            let uuid = parts.iter().fold(0u128, |all, part| {
                all << 32 | u128::from(part.cast_unsigned())
            });
            Destination::Entity {
                uuid: Uuid(uuid),
                y_offset: to.get("y_offset").map_or(Some(0.0), float)?,
            }
        }
        _ => return None,
    };
    Some(Data::Vibration {
        destination,
        ticks: whole(c, "arrival_in_ticks")?,
    })
}

impl Ctx {
    /// The particle that `text` writes: an argument of the kind `particle`. Needs
    /// `host:registry/read` and, for the particles of a block, `host:blocks/read`.
    ///
    /// # Errors
    ///
    /// The text does not read, or a permission is missing.
    pub fn parse_particle(&mut self, text: &str) -> Result<Particle, Error> {
        let (name, options) = bracketed(text, '{', '}').ok_or_else(|| bad(text))?;
        let name: String = name.strip_prefix("minecraft:").unwrap_or(name).into();
        let c = match options {
            None => Compound::new(),
            Some(inside) => match self.parse_snbt(&alloc::format!("{{{inside}}}"))? {
                Tag::Compound(c) => c,
                _ => return Err(bad(text)),
            },
        };
        let data = self.options(&name, &c).ok_or_else(|| bad(text))?;
        Ok(Particle::with(name, data))
    }

    fn options(&mut self, name: &str, c: &Compound) -> Option<Data> {
        let number = |key| c.get(key).and_then(float);
        let rgb = |key| color(c.get(key));
        Some(match name {
            "dust" => Data::Dust {
                color: rgb("color")?.0,
                scale: number("scale")?,
            },
            "dust_color_transition" => Data::Transition {
                from: rgb("from_color")?.0,
                to: rgb("to_color")?.0,
                scale: number("scale")?,
            },
            "entity_effect" | "flash" | "tinted_leaves" => {
                let (color, alpha) = rgb("color")?;
                Data::Tint { color, alpha }
            }
            "effect" | "instant_effect" => Data::Spell {
                color: rgb("color").map_or(Rgb(255, 255, 255), |c| c.0),
                power: number("power").unwrap_or(1.0),
            },
            "block" | "block_marker" | "falling_dust" | "dust_pillar" | "block_crumble" => {
                Data::Block(self.particle_block(c.get("block_state")?)?)
            }
            "dragon_breath" => Data::Amount(number("power").unwrap_or(1.0)),
            "sculk_charge" => Data::Amount(number("roll")?),
            "shriek" => Data::Delay(whole(c, "delay")?),
            "trail" => {
                let Some(Tag::List(to)) = c.get("target") else {
                    return None;
                };
                let mut to = to.iter().map(|v| match v {
                    Tag::Double(v) => Some(*v),
                    other => float(other).map(f64::from),
                });
                let mut next = || to.next().flatten();
                Data::Trail {
                    target: Vec3::new(next()?, next()?, next()?),
                    color: rgb("color")?.0,
                    ticks: whole(c, "duration")?,
                }
            }
            "item" => Data::Item(Box::new(self.particle_item(c.get("item")?)?)),
            "vibration" => vibration(c)?,
            // The others take no options.
            _ => Data::None,
        })
    }

    /// `"stick"` or `{id:"stick",count:2,components:{...}}`, of an item that exists.
    fn particle_item(&mut self, value: &Tag) -> Option<Item> {
        let (name, count, components) = match value {
            Tag::String(name) => (name, 1, None),
            Tag::Compound(c) => {
                let Some(Tag::String(name)) = c.get("id") else {
                    return None;
                };
                let count = whole(c, "count").map_or(Some(1), |n| u8::try_from(n).ok())?;
                (name, count, c.get("components"))
            }
            _ => return None,
        };
        self.item_properties(name).ok()?;
        let mut item = Item::new(&namespaced(name)).count(count);
        if let Some(Tag::Compound(components)) = components {
            for (id, value) in components {
                item = match (id.strip_prefix('!'), id.as_str(), value) {
                    (Some(removed), ..) => item.without(removed),
                    (None, "minecraft:damage" | "damage", Tag::Int(used)) => {
                        item.damage(u32::try_from(*used).ok()?)
                    }
                    (None, _, value) => item.component(&namespaced(id), value.clone()),
                };
            }
        }
        Some(item)
    }

    /// The state ID of `"stone"` or `{Name:"oak_stairs",Properties:{facing:"east"}}`.
    fn particle_block(&mut self, value: &Tag) -> Option<u32> {
        let name = match value {
            Tag::String(name) => name.clone(),
            Tag::Compound(c) => {
                let Some(Tag::String(name)) = c.get("Name") else {
                    return None;
                };
                let mut name = name.clone();
                if let Some(Tag::Compound(properties)) = c.get("Properties") {
                    let lines = properties.iter().filter_map(|(k, v)| match v {
                        Tag::String(v) => Some(alloc::format!("{k}={v}")),
                        _ => None,
                    });
                    let lines: Vec<String> = lines.collect();
                    name = alloc::format!("{name}[{}]", lines.join(","));
                }
                name
            }
            _ => return None,
        };
        self.block_state(&namespaced(&name))
            .ok()
            .map(|state| state.0)
    }
}
