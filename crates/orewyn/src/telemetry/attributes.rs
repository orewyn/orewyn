//! The attributes of log lines, spans and metrics.

/// What a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text.
    Text,
    /// A whole number.
    Int,
    /// A number, in the unit that the description names.
    Double,
    /// Yes or no.
    Bool,
}

impl Kind {
    /// The name of the type in the OpenTelemetry conventions.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Text => "string",
            Self::Int => "int",
            Self::Double => "double",
            Self::Bool => "boolean",
        }
    }
}

/// The namespaces that extend the semantic conventions. `orewyn` is not among them: a name
/// says what a thing is, not whose code it is.
pub const OUR_NAMESPACES: &[&str] = &["cluster", "minecraft", "player", "plugin"];

/// One attribute.
#[derive(Debug, Clone, Copy)]
pub struct Attribute {
    /// The full name.
    pub name: &'static str,
    /// What its value is.
    pub kind: Kind,
    /// What it says.
    pub about: &'static str,
}

impl Attribute {
    /// Whether the name is an extension of ours, and not one of the
    /// OpenTelemetry semantic conventions.
    #[must_use]
    pub fn is_extension(&self) -> bool {
        OUR_NAMESPACES
            .iter()
            .any(|ours| self.name.split('.').next() == Some(ours))
    }
}

const fn text(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Text,
        about,
    }
}

const fn int(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Int,
        about,
    }
}

const fn double(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Double,
        about,
    }
}

const fn boolean(name: &'static str, about: &'static str) -> Attribute {
    Attribute {
        name,
        kind: Kind::Bool,
        about,
    }
}

/// Every attribute, by name.
pub const ALL: &[Attribute] = &[
    int("cluster.call.id", "A call between two instances."),
    text(
        "exception.message",
        "What went wrong, as the error says it.",
    ),
    text("file.path", "A file or a folder."),
    int("file.size", "Size of a file, in bytes."),
    text(
        "minecraft.access_list",
        "An access list, such as the operators or the bans.",
    ),
    text("minecraft.advancement.id", "An advancement."),
    text("minecraft.backup.name", "A backup."),
    text(
        "minecraft.block.id",
        "A block type, such as `minecraft:stone`.",
    ),
    text(
        "minecraft.command.line",
        "A command with its arguments, as a data pack holds it.",
    ),
    text("minecraft.command.name", "A command without its arguments."),
    text("minecraft.config.key", "A key of a config file."),
    int(
        "minecraft.config.version",
        "The schema version of a config file.",
    ),
    text(
        "minecraft.entity.component",
        "A component of the entity store.",
    ),
    text(
        "minecraft.entity.type",
        "An entity type, such as `minecraft:zombie`.",
    ),
    text(
        "minecraft.function.id",
        "A function or a function tag of a data pack.",
    ),
    text("minecraft.item.component", "A component of an item."),
    text("minecraft.item.drop", "A drop as a plugin wrote it."),
    text(
        "minecraft.item.id",
        "An item type, such as `minecraft:apple`.",
    ),
    text("minecraft.loot_table.id", "A loot table."),
    int(
        "minecraft.operation.done",
        "How much of a long operation is done.",
    ),
    int(
        "minecraft.operation.dropped",
        "How many things were dropped or wait: the message says which.",
    ),
    double(
        "minecraft.operation.duration",
        "How long the operation took, in seconds.",
    ),
    double(
        "minecraft.operation.interval",
        "The time between two looks at something, in seconds.",
    ),
    double(
        "minecraft.operation.limit",
        "The limit that was reached. A time is in seconds.",
    ),
    int(
        "minecraft.operation.total",
        "How much a long operation has to do.",
    ),
    text("minecraft.packet.name", "A packet of the Java protocol."),
    text(
        "minecraft.storage.operation",
        "A change of the stored worlds.",
    ),
    text(
        "minecraft.structure.id",
        "A structure or a pool of structure pieces.",
    ),
    text("minecraft.test.id", "A game test."),
    int(
        "minecraft.tick.number",
        "A tick, counted from the start of the instance.",
    ),
    int(
        "minecraft.world.chunk.count",
        "Chunks that an operation handled.",
    ),
    text("minecraft.world.chunk.position", "The X and Z of a chunk."),
    int("minecraft.world.chunk.ready", "Chunks that became ready."),
    int(
        "minecraft.world.chunk.unloaded",
        "Chunks that were unloaded.",
    ),
    int(
        "minecraft.world.chunk.upgraded",
        "Chunks that were brought to the current data version.",
    ),
    text(
        "minecraft.world.export.lost",
        "What the format of an exported world cannot hold.",
    ),
    text("minecraft.world.id", "A world."),
    boolean("minecraft.world.persistent", "Whether a world is saved."),
    text(
        "minecraft.world.region.from",
        "The regions that a merge or a split starts from.",
    ),
    text("minecraft.world.region.id", "A region of a world."),
    text(
        "minecraft.world.region.into",
        "The regions that a merge or a split results in.",
    ),
    text("minecraft.world.template.id", "A world template."),
    text(
        "network.peer.address",
        "IP address of the other end of a connection. Redacted unless `log.player-addresses` is on.",
    ),
    int(
        "network.peer.port",
        "Port of the other end of a connection.",
    ),
    text("plugin.event.id", "An event of the host or a plugin."),
    text("plugin.event.parent_id", "The event that raised this one."),
    text("plugin.id", "A plugin, such as `acme:arena`."),
    text("plugin.ids", "Several plugins, separated by commas."),
    text("plugin.package", "The file that holds a plugin."),
    int("plugin.traps", "How often a plugin has trapped."),
    text("rpc.method", "A method of the management protocol."),
    text(
        "server.address",
        "The address that an instance listens on, or that it calls.",
    ),
    int(
        "server.port",
        "The port that an instance listens on, or that it calls.",
    ),
    text(
        "service.peer.name",
        "The name of another instance of the cluster.",
    ),
    text("user.id", "The UUID of a player."),
    text("user.name", "The profile name of a player."),
];

/// The attribute with this name.
#[must_use]
pub fn find(name: &str) -> Option<&'static Attribute> {
    ALL.iter().find(|a| a.name == name)
}

#[cfg(test)]
#[path = "attributes_tests.rs"]
mod tests;
