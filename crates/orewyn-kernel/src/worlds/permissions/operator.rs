//! The rights of operators, each a named permission with an operator level as its default
//! ([ADR-3530](../../../../../docs/adr/ADR-3530-the-rights-of-operators-are-permissions.md)).

/// One right of operators.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Right {
    pub name: &'static str,
    /// The operator level that has it, unless `commands.permissions` gives another.
    pub level: u8,
    pub description: &'static str,
}

/// Selectors such as `@a`.
pub(crate) const SELECTOR: Right =
    right("orewyn:selector", 2, "Use selectors such as @a in commands");
/// Command, structure, jigsaw, test and light blocks, and the data of signs, lecterns and
/// spawners on an item, for a creative player.
pub(crate) const GAME_MASTER_BLOCKS: Right = right(
    "orewyn:game-master-blocks",
    2,
    "Use command blocks and the other game master blocks",
);
/// Building inside spawn protection.
pub(crate) const BUILD_AT_SPAWN: Right = right(
    "orewyn:spawn-protection.bypass",
    1,
    "Build inside spawn protection",
);
/// Hearing what the commands of others did.
pub(crate) const HEAR_COMMANDS: Right = right(
    "orewyn:notify.commands",
    1,
    "Hear what the commands of others did",
);
/// The warnings for operators: failing saves and a nearly full disk.
pub(crate) const HEAR_WARNINGS: Right = right(
    "orewyn:notify.warnings",
    3,
    "Get the warnings for operators",
);

/// Every right.
pub(crate) const ALL: [Right; 5] = [
    SELECTOR,
    GAME_MASTER_BLOCKS,
    BUILD_AT_SPAWN,
    HEAR_COMMANDS,
    HEAR_WARNINGS,
];

const fn right(name: &'static str, level: u8, description: &'static str) -> Right {
    Right {
        name,
        level,
        description,
    }
}
