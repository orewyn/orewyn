//! What one mob has of its own, as the provider of its mobs gives it
//! ([ADR-0750](../../../../docs/adr/ADR-0750-each-mob-has-the-attributes-that-its-provider-gives-it.md)),
//! and what plugins change of it
//! ([ADR-0771](../../../../docs/adr/ADR-0771-plugins-change-attribute-modifiers.md)).

use orewyn_shared::world::mobs::MobAttributes;

use super::{Cube, Entity};
use crate::kernel::combat::Changed;
use crate::kernel::entities::walker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{
    AttributeKind, AttributeModifier, AttributesRead, SavedAttribute, loaded_attributes,
    saved_attributes,
};
use orewyn_contracts::logs::{self, Quote};

mod heed;

impl Entity {
    /// The `max_health` that it has of its own: what a plugin set, else that of its body,
    /// else that of its attributes. Modifiers are not in it.
    pub(crate) fn own_max_health(&self) -> Option<f32> {
        let body = self.body.as_ref().map(|body| body.health);
        let given = self.attributes.map(|a| a.health);
        #[expect(clippy::cast_possible_truncation, reason = "1 to 1024")]
        let set = self.bases.get("max_health").map(|&v| v as f32);
        set.or(body).or(given)
    }

    /// What plugins changed of its attributes.
    pub(crate) fn changes(&self) -> Changed<'_> {
        Changed {
            bases: &self.bases,
            modifiers: &self.modifiers,
        }
    }

    /// `own` as plugins changed the attribute `name`: the base that one set, else `own`,
    /// with the modifiers that they added.
    pub(crate) fn changed(&self, name: &str, own: f64) -> f64 {
        let set = self.bases.get(name).copied();
        let added = self.modifiers.of(name);
        match AttributeKind::named(name) {
            Some(a) if set.is_some() || !added.is_empty() => a.total(set.unwrap_or(own), added),
            _ => own,
        }
    }

    /// Whether a plugin set or modified the attribute `name`.
    pub(super) fn has_changed(&self, name: &str) -> bool {
        self.bases.contains_key(name) || !self.modifiers.of(name).is_empty()
    }

    /// Gives a mob that walks the `jump_strength` and `step_height` that plugins changed,
    /// after its body was made again.
    pub(super) fn heed_build(&mut self) {
        for name in ["jump_strength", "step_height"] {
            if self.has_changed(name) {
                set_build(self, name);
            }
        }
    }

    /// What plugins changed of its attributes, as it is saved. It is empty for nothing.
    pub(super) fn saved_changes(&self) -> Vec<u8> {
        let saved = saved_attributes(&self.bases, &self.modifiers);
        if saved.is_empty() {
            return Vec::new();
        }
        serde_json::to_vec(&saved).unwrap_or_default()
    }

    /// Gives it what was saved of the attributes that plugins changed.
    pub(super) fn load_changes(&mut self, saved: &[u8]) {
        let saved: Vec<SavedAttribute> = serde_json::from_slice(saved).unwrap_or_default();
        (self.bases, self.modifiers) = loaded_attributes(&saved);
    }

    /// `base` with the modifiers that plugins added to the attribute `name`.
    pub(super) fn modified(&self, name: &str, base: f32) -> f32 {
        let added = self.modifiers.of(name);
        let Some(attribute) = AttributeKind::named(name).filter(|_| !added.is_empty()) else {
            return base;
        };
        #[expect(clippy::cast_possible_truncation, reason = "the ranges fit")]
        let total = attribute.total(f64::from(base), added) as f32;
        total
    }
}

/// Gives a mob that walks its `jump_strength` or `step_height` again.
fn set_build(e: &mut Entity, name: &str) {
    let own = e.kind.info().and_then(|k| walker(k.name, e.position));
    let Some(own) = own else {
        return;
    };
    let step = name == "step_height";
    let own = if step { own.build.step } else { own.build.jump };
    #[expect(clippy::cast_possible_truncation, reason = "the ranges fit")]
    let base = e.bases.get(name).map_or(own, |&v| v as f32);
    let value = e.modified(name, base);
    let Some(body) = &mut e.living else {
        return;
    };
    if step {
        body.build.step = value;
    } else {
        body.build.jump = value;
    }
}

impl State {
    /// The `max_health` of a mob without its modifiers: its own, else that of its type.
    pub(crate) fn base_max_health(&self, e: &Entity) -> Option<f32> {
        e.own_max_health()
            .or_else(|| e.mannequin_health())
            .or_else(|| {
                let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref()?;
                let of_type = mobs.health(e.kind.info()?.name, e.tame.is_some())?;
                Some(Cube::of(e).map_or(of_type, Cube::health))
            })
    }

    /// The base values that a mob has and its modifiers, for plugins to read. A base is
    /// what a plugin set, else what the mob has of its own, else the default of the
    /// attribute. No default is right for `movement_speed`.
    pub(crate) fn mob_attributes(&self, id: EntityId, e: &Entity) -> AttributesRead {
        // What clients that ride it are told, which its own values are part of.
        let mount = self.mount_of_grown(id);
        let walks = e.kind.info().and_then(|k| walker(k.name, e.position));
        let walks = walks.map(|w| w.build);
        let mut read = AttributesRead::new(e.modifiers.clone(), |a| {
            if let Some(&set) = e.bases.get(a.name) {
                return Some(set);
            }
            match a.name {
                "max_health" => self.base_max_health(e).map(f64::from),
                "movement_speed" => mount
                    .as_ref()
                    .map(|m| m.speed)
                    .or_else(|| self.own_speed(e)),
                "jump_strength" => mount
                    .as_ref()
                    .map(|m| m.jump)
                    .or_else(|| e.attributes.map(|own| own.jump))
                    .or_else(|| walks.map(|b| f64::from(b.jump)))
                    .or(Some(a.default)),
                "step_height" => walks.map(|b| f64::from(b.step)).or(Some(a.default)),
                _ => Some(a.default),
            }
        });
        read.worn = self.mob_worn(e);
        read
    }

    /// Sets the base value of an attribute of a mob, or gives it its own again with `None`.
    pub(crate) fn set_mob_base(&mut self, id: EntityId, name: &'static str, value: Option<f64>) {
        self.change_mob_attribute(id, name, |e| {
            match value {
                Some(value) => e.bases.insert(name, value),
                None => e.bases.remove(name),
            };
        });
    }

    /// Adds a modifier to an attribute of a mob.
    pub(crate) fn add_mob_modifier(
        &mut self,
        id: EntityId,
        name: &'static str,
        modifier: AttributeModifier,
    ) {
        self.change_mob_attribute(id, name, |e| e.modifiers.add(name, modifier));
    }

    /// Takes the modifier with `modifier` as its ID off an attribute of a mob.
    pub(crate) fn remove_mob_modifier(&mut self, id: EntityId, name: &str, modifier: &str) {
        self.change_mob_attribute(id, name, |e| e.modifiers.remove(name, modifier));
    }

    /// Changes what plugins hold of the attribute `name` and applies what the mob heeds:
    /// the rest of what it heeds is read where it is used
    /// ([ADR-2535](../../../../docs/adr/ADR-2535-changed-attributes-are-saved.md)).
    fn change_mob_attribute(&mut self, id: EntityId, name: &str, change: impl FnOnce(&mut Entity)) {
        // Read first: a mob that was never hurt has the full health of its old maximum.
        let health = (name == "max_health")
            .then(|| self.mob_at(id).map(|mob| mob.living.health))
            .flatten();
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        change(e);
        if matches!(name, "jump_strength" | "step_height") {
            set_build(e, name);
        }
        let world = e.world().clone();
        if let (Some(health), Some(mut mob)) = (health, self.mob_at(id)) {
            mob.living.health = health.min(mob.living.max_health());
            self.keep_mob(id, &mob.living);
        }
        // The rider of a mount moves it by what its client is told.
        if matches!(name, "movement_speed" | "jump_strength" | "max_health") {
            self.tracking.attributes(world, id);
        }
    }

    /// Gives `id` the values, which its viewers are told. Values that no mob has are refused.
    pub(super) fn give_attributes(&mut self, id: EntityId, attributes: MobAttributes) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if !attributes.is_valid() {
            self.refuse_attributes(id);
            return;
        }
        if e.attributes == Some(attributes) {
            return;
        }
        e.attributes = Some(attributes);
        e.parents = None;
        e.wounds.health = e.wounds.health.map(|h| h.min(attributes.health));
        let world = e.world().clone();
        self.tracking.attributes(world, id);
    }

    fn refuse_attributes(&self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let chunks = self.chunks.get(e.world());
        let mobs = chunks.and_then(|c| c.providers.mobs.as_ref());
        let Some(plugin) = mobs.and_then(|m| m.plugin()) else {
            return;
        };
        let kind = e.kind.info().map_or("", |k| k.name);
        let why = format!("the attributes of a `{kind}` are out of bounds");
        if let Some(why) = logs::quote(plugin, Quote::Refusal, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "the attributes of a mob refused"
            );
        }
    }
}
