//! The words that the rules of the SDK's public API know.

/// Each rule and how to keep it.
pub(super) const RULES: [(&str, &str); 9] = [
    (
        "position",
        "use `BlockPos`, `ChunkPos`, `Vec3` or `Rotation`",
    ),
    ("uuid", "use `Uuid`"),
    (
        "ticket",
        "use the one `Ticket`, and `Answer<T>` for what comes back",
    ),
    ("text", "take `impl Into<Text>`"),
    (
        "verb",
        "a call that changes something starts with a verb of the list in `words.rs`",
    ),
    ("read", "a read takes `&self`"),
    ("everyone", "end the name with `_for_all`"),
    ("viewer", "`viewer` is the first parameter"),
    (
        "closed",
        "add `#[non_exhaustive]`, or `// closed: <reason>` above the attributes",
    ),
];

/// How a call that changes or starts something begins. A read is a noun, or starts with `has`,
/// `is`, `parse` or `with`. Add a verb only when no verb here says the same.
pub(super) const VERBS: [&str; 88] = [
    "add", "after", "animate", "answer", "attach", "bite", "break", "build", "cancel", "claim",
    "clear", "close", "copy", "create", "damage", "delete", "describe", "detach", "disguise",
    "dismount", "dress", "drive", "end", "equip", "every", "execute", "explode", "export", "fetch",
    "fill", "find", "give", "grant", "grow", "hide", "keep", "kick", "kill", "load", "locate",
    "log", "look", "merge", "migrate", "mount", "move", "open", "outline", "pause", "ping",
    "place", "play", "push", "raise", "release", "reload", "remove", "render", "respond",
    "restart", "restore", "resume", "revoke", "roll", "run", "save", "schedule", "select", "send",
    "set", "share", "show", "sleep", "spawn", "spectate", "start", "step", "stop", "strike",
    "suggest", "summon", "take", "teleport", "transfer", "turn", "visit", "wake", "write",
];

/// Calls that keep these names, although the first word is not in `VERBS`. `block` reads, but it
/// takes `&mut self` because it keeps the section for the next read.
pub(super) const KNOWN: [&str; 14] = [
    "block",
    "bone_meal",
    "cluster_call",
    "info",
    "reset_world",
    "resolve",
    "select_slot",
    "sense",
    "sprint_ticks",
    "store_cookie",
    "tell",
    "transaction",
    "unload_world",
    "warn",
];

/// Types that name a place or a direction without saying which.
pub(super) const LOOSE: [&str; 6] = [
    "[i32 ; 3]",
    "[i32 ; 2]",
    "[f64 ; 3]",
    "(f64 , f64)",
    "[f32 ; 2]",
    "(f32 , f32)",
];
