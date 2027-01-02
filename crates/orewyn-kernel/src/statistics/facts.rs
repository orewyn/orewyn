//! What a player did, told to the plugins that listen after it happened. Nothing waits for
//! an answer, so listening holds nothing back.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// Who killed a player.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Killer<'a> {
    /// Nothing that lives, such as lava.
    None,
    /// A mob, by the name of its type.
    Mob(&'a str),
    Player(EntityId),
}

/// Something that happened to a player.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Fact<'a> {
    Used(&'a str),
    Crafted(&'a str, u32),
    /// The name of a recipe of the book.
    UsedRecipe(&'a str),
    Dropped(&'a str, u32),
    PickedUp(&'a str, u32),
    Mined(&'a str),
    Broke(&'a str),
    /// Named as vanilla names the statistic, without `minecraft:`.
    Interacted(&'a str),
    Fell(f64),
    /// Blocked, resisted, absorbed and taken health points.
    Hurt([f32; 4]),
    /// Health that a player took from another, and whether it was a swing or a stab.
    Hit(f32, bool),
    Died(Killer<'a>),
    Quit,
}

impl Fact<'_> {
    const fn event(&self) -> &'static str {
        match self {
            Self::Used(_) => "orewyn:player/used",
            Self::Crafted(..) => "orewyn:player/crafted",
            Self::UsedRecipe(_) => "orewyn:player/used-recipe",
            Self::Dropped(..) => "orewyn:player/dropped",
            Self::PickedUp(..) => "orewyn:player/picked-up",
            Self::Mined(_) => "orewyn:player/mined",
            Self::Broke(_) => "orewyn:player/broke",
            Self::Interacted(_) => "orewyn:player/interacted",
            Self::Fell(_) => "orewyn:player/fell",
            Self::Hurt(_) => "orewyn:player/hurt",
            Self::Hit(..) => "orewyn:player/hit",
            Self::Died(_) => "orewyn:player/died",
            Self::Quit => "orewyn:player/quit",
        }
    }
}

impl State {
    /// Keeps a fact for the plugins that listen; it is raised with what else was raised.
    pub(crate) fn tell_fact(&mut self, player: EntityId, fact: Fact<'_>) {
        let event = fact.event();
        let online = self.members.contains_key(&player) || self.roster.has(player);
        if !online || !self.watched(event) {
            return;
        }
        let rest = match fact {
            Fact::Used(name)
            | Fact::UsedRecipe(name)
            | Fact::Mined(name)
            | Fact::Broke(name)
            | Fact::Interacted(name) => name.as_bytes().to_vec(),
            Fact::Crafted(item, count)
            | Fact::Dropped(item, count)
            | Fact::PickedUp(item, count) => [&count.to_le_bytes()[..], item.as_bytes()].concat(),
            Fact::Fell(blocks) => blocks.to_le_bytes().to_vec(),
            Fact::Hurt(points) => points.iter().flat_map(|p| p.to_le_bytes()).collect(),
            Fact::Hit(health, swing) => [&health.to_le_bytes()[..], &[u8::from(swing)]].concat(),
            Fact::Died(Killer::None) => vec![0],
            Fact::Died(Killer::Mob(mob)) => [&[1], mob.as_bytes()].concat(),
            Fact::Died(Killer::Player(killer)) => {
                let handle = self.handles.ensure(killer);
                let slot = handle.slot.to_le_bytes();
                [&[2][..], &slot, &handle.generation.to_le_bytes()].concat()
            }
            Fact::Quit => Vec::new(),
        };
        self.news.facts.push((player, event, rest));
    }

    /// The player used an item and it did something.
    pub(crate) fn used(&mut self, player: EntityId, item: &str) {
        self.tell_fact(player, Fact::Used(item));
    }

    /// The player did what vanilla counts under `minecraft:<act>`.
    pub(crate) fn interacted(&mut self, player: EntityId, act: &str) {
        self.tell_fact(player, Fact::Interacted(act));
    }

    /// The items of `stack` that the player threw away, or that fell from them.
    pub(crate) fn tell_drop(&mut self, player: EntityId, stack: &ItemStack) {
        let count = u32::from(stack.count);
        self.tell_fact(player, Fact::Dropped(&stack.kind.name, count));
    }

    /// What a click took out of a crafting or other output slot.
    pub(crate) fn tell_crafted(&mut self, player: EntityId, made: Option<&ItemStack>, count: u32) {
        if let Some(made) = made.filter(|_| count > 0) {
            self.tell_fact(player, Fact::Crafted(&made.kind.name, count));
        }
    }

    /// An item entity's stack went into the inventory.
    pub(crate) fn picked_up(&mut self, player: EntityId, item: &str, count: u32) {
        self.tell_fact(player, Fact::PickedUp(item, count));
    }

    /// The player left, or is about to: plugins hear of it while its handle still works.
    pub(crate) fn say_goodbye(&mut self, uuid: uuid::Uuid) {
        if let Some(&player) = self.players.get(&uuid)
            && self.watched(Fact::Quit.event())
        {
            self.tell_fact(player, Fact::Quit);
            self.post_raised();
        }
    }

    /// The instance stops, which disconnects everyone: each leaves as [`Self::say_goodbye`]
    /// tells it, all in one post.
    pub(crate) fn say_goodbyes(&mut self) {
        let online: Vec<_> = self.players.values().copied().collect();
        for player in online {
            self.tell_fact(player, Fact::Quit);
        }
        self.post_raised();
    }
}
