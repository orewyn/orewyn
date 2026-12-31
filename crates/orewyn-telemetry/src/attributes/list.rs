//! The list itself, by name.

use super::{Attribute, boolean, double, int, text};

/// Every attribute, by name.
pub const ALL: &[Attribute] = &[
    int("cluster.call.id", "A call between two instances."),
    text("cpu.mode", "`user` or `system`.").few(),
    text("db.operation.name", "`batch` or `migrate`.").few(),
    text("db.system.name", "`sqlite`, `mysql` or `postgresql`.").few(),
    text(
        "error.type",
        "The class of a failure, from a small set. Absent on success.",
    )
    .few(),
    text(
        "exception.message",
        "What went wrong, as the error says it.",
    ),
    text("file.path", "A file or a folder."),
    int("file.size", "Size of a file, in bytes."),
    text(
        "http.request.method",
        "The method of a request, or `_OTHER` for one that HTTP does not know.",
    )
    .few(),
    int("http.response.status_code", "The status of a response.").few(),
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
    text(
        "minecraft.command.permission",
        "The permission of a command.",
    ),
    text("minecraft.config.key", "A key of a config file."),
    text(
        "minecraft.config.reason",
        "Why a key of a config file is not used, or is used with a change.",
    ),
    int(
        "minecraft.config.version",
        "The schema version of a config file.",
    ),
    text(
        "minecraft.datapack.kinds",
        "The kinds of files of a data pack that are not read.",
    ),
    text(
        "minecraft.entity.component",
        "A component of the entity store.",
    ),
    int("minecraft.entity.id", "An entity of this instance."),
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
    text("minecraft.recipe.id", "A recipe."),
    text(
        "minecraft.storage.operation",
        "A change of the stored worlds.",
    ),
    text(
        "minecraft.structure.id",
        "A structure or a pool of structure pieces.",
    ),
    text("minecraft.tag.id", "A tag, such as `minecraft:logs`."),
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
    text("minecraft.world.template.id", "A world template."),
    text("network.io.direction", "`receive` or `transmit`.").few(),
    text(
        "network.peer.address",
        "IP address of the other end of a connection. Redacted unless `log.player-addresses` is on.",
    ),
    int(
        "network.peer.port",
        "Port of the other end of a connection.",
    ),
    text(
        "plugin.attributes",
        "What a plugin adds to its own line; written as attributes of their own.",
    ),
    text("plugin.event.id", "An event of the host or a plugin."),
    text("plugin.event.parent_id", "The event that raised this one."),
    text("plugin.id", "A plugin, such as `acme:arena`.").few(),
    text("plugin.ids", "Several plugins, separated by commas."),
    text("plugin.package", "The file that holds a plugin."),
    text("plugin.state", "`running`, `paused` or `failing`.").few(),
    int("plugin.traps", "How often a plugin has trapped."),
    text("rpc.method", "A method of the management protocol."),
    text(
        "server.address",
        "The address that an instance listens on, or that it calls.",
    )
    .few(),
    int(
        "server.port",
        "The port that an instance listens on, or that it calls.",
    )
    .few(),
    text(
        "service.peer.name",
        "The name of another instance of the cluster.",
    ),
    text("url.path", "The path of a URL, without its query."),
    text("url.scheme", "The scheme of a URL.").few(),
    text("user.id", "The UUID of a player."),
    text("user.name", "The profile name of a player."),
];
