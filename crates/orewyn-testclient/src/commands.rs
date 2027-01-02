//! What the instance last sent that a client keeps: the command tree and the time.

use crate::protocol::generated::play::clientbound::Commands;
use crate::protocol::generated::play::clientbound::InitializeBorder;
use crate::protocol::generated::types::CommandNode;

use crate::tools::testclient::client::TestClient;

/// What a client was told of the time.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct TimeTold {
    /// The last `(game time, day time)`.
    pub(crate) last: Option<(i64, i64)>,
    /// How many updates came.
    pub(crate) updates: u64,
    /// The ticks of day time for each tick, as the last one says.
    pub(crate) rate: f32,
}

/// The weather as a client was told it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sky {
    /// Whether rain started and has not stopped.
    pub raining: bool,
    /// The rain level, 0 to 1.
    pub rain: f32,
    /// The thunder level, 0 to 1.
    pub thunder: f32,
}

impl Sky {
    /// Follows one game event.
    pub(crate) fn hear(&mut self, event: u8, param: f32) {
        match event {
            1 => (self.raining, self.rain) = (true, 0.0),
            2 => (self.raining, self.rain) = (false, 1.0),
            7 => self.rain = param,
            8 => self.thunder = param,
            _ => {}
        }
    }
}

impl TestClient {
    /// The last `(game time, day time)` that the instance sent.
    #[must_use]
    pub const fn time(&self) -> Option<(i64, i64)> {
        self.time.last
    }

    /// How many time updates came, and the ticks of day time that the last one says the
    /// client counts for each tick.
    #[must_use]
    pub const fn time_updates(&self) -> (u64, f32) {
        (self.time.updates, self.time.rate)
    }

    /// The weather as the instance last told it.
    #[must_use]
    pub const fn sky(&self) -> Sky {
        self.sky
    }

    /// The last `(tick rate, frozen)` that the instance sent; `None` while it
    /// never said, which means 20 and not frozen.
    #[must_use]
    pub const fn ticking(&self) -> Option<(f32, bool)> {
        self.ticking.0
    }

    /// The ticks of the last step that the instance told the client.
    #[must_use]
    pub const fn step(&self) -> Option<i32> {
        self.ticking.1
    }

    /// The world border that the instance last sent.
    #[must_use]
    pub const fn border(&self) -> Option<&InitializeBorder> {
        self.border.as_ref()
    }

    /// The operator level that the instance last told the client.
    #[must_use]
    pub const fn operator_level(&self) -> Option<u8> {
        self.operator_level
    }

    /// The lines that the last command tree allows, such as
    /// `gamemode <mode>`: one for each node that runs a command.
    #[must_use]
    pub fn command_tree(&self) -> &[String] {
        &self.tree
    }

    /// The nodes of the last command tree that are flagged as restricted, such
    /// as `gamemode <mode>`: a client asks before a click runs a command that
    /// needs one of them.
    #[must_use]
    pub fn restricted_commands(&self) -> &[String] {
        &self.restricted
    }
}

impl TestClient {
    pub(crate) fn learn_commands(&mut self, tree: &Commands) {
        (self.tree, self.restricted) = lines(tree);
    }
}

/// The lines that run a command, and the lines of the restricted nodes.
fn lines(packet: &Commands) -> (Vec<String>, Vec<String>) {
    let (mut run, mut restricted) = (Vec::new(), Vec::new());
    let root = usize::try_from(packet.root_index.0).unwrap_or(0);
    walk(packet, root, "", &mut |node, line| {
        if node.executable {
            run.push(line.to_owned());
        }
        if node.restricted {
            restricted.push(line.to_owned());
        }
    });
    run.sort();
    restricted.sort();
    (run, restricted)
}

/// The nodes make a tree: the instance sends no redirects.
fn walk(packet: &Commands, at: usize, above: &str, seen: &mut impl FnMut(&CommandNode, &str)) {
    let Some(node) = packet.nodes.get(at) else {
        return;
    };
    let word = match (&node.literal, &node.argument) {
        (Some(l), _) => l.as_str().to_owned(),
        (None, Some(a)) => format!("<{}>", a.name.as_str()),
        (None, None) => String::new(),
    };
    let line = format!("{above} {word}").trim().to_owned();
    seen(node, &line);
    for child in node.children.iter() {
        walk(packet, usize::try_from(child.0).unwrap_or(0), &line, seen);
    }
}
