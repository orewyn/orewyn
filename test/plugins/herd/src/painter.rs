//! The sheep of `test:herd`, which takes a dye colour by what it is told of colours: the lamb of
//! a red and a blue sheep turns purple, and a sheared red sheep turns lime. Two in love have a
//! baby.

use orewyn::chunks::mobs::{MobAction, MobLooks, MobMind, MobSenses, MobWorld};

/// A sheep that the inner mind moves.
#[derive(Debug)]
pub struct Painter<M>(pub M);

impl<M: MobMind> MobMind for Painter<M> {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let of = |color| senses.parent_colors.is_some_and(|p| p.contains(&color));
        let paint = if of("red") && of("blue") {
            Some("purple")
        } else if senses.sheared && senses.color == Some("red") {
            Some("lime")
        } else {
            None
        };
        let mate = senses
            .peers
            .iter()
            .find(|p| senses.in_love && p.in_love && p.id != senses.id);
        let mate = mate.map(|p| p.id);
        let action = self.0.tick(senses, world);
        MobAction {
            mate,
            looks: paint.map_or_else(MobLooks::default, |c| MobLooks::default().name("color", c)),
            ..action
        }
    }
}
