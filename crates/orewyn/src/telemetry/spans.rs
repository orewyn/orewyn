//! The spans that an instance records, by name
//! ([telemetry](../../../../docs/design/telemetry.md#traces)). A span that is
//! not here is refused by `cargo xtask check`.

/// Who waits for whom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Work that was asked for over the network.
    Server,
    /// A call that the instance waits for.
    Client,
    /// Anything else.
    Internal,
}

impl Kind {
    /// The name in the reference.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Server => "server",
            Self::Client => "client",
            Self::Internal => "internal",
        }
    }
}

/// One span.
#[derive(Debug, Clone, Copy)]
pub struct Span {
    /// Its name, as the exporter sends it.
    pub name: &'static str,
    /// Its kind.
    pub kind: Kind,
    /// The span that it is in; empty for the root of a trace.
    pub parent: &'static str,
    /// What it covers.
    pub about: &'static str,
}

const fn span(name: &'static str, kind: Kind, parent: &'static str, about: &'static str) -> Span {
    Span {
        name,
        kind,
        parent,
        about,
    }
}

/// The span of one tick, which is exported only when the tick was slow.
pub const TICK: Span = span(
    "minecraft.tick",
    Kind::Internal,
    "",
    "One tick. Exported with all that is in it when it took at least `otlp.slow-tick-ms`.",
);

/// Every span, by name.
pub const ALL: &[Span] = &[
    span(
        "cluster.claim",
        Kind::Server,
        "player.join",
        "A claim of a key on the service instance, such as that of a player who joins.",
    ),
    span(
        "db.client.request",
        Kind::Client,
        "",
        "A request of a plugin to its database, with the wait for a connection. Its name at the collector is the operation, `batch` or `migrate`.",
    ),
    span(
        "http.client.request",
        Kind::Client,
        "player.login",
        "A request to the Minecraft session service. Its name at the collector is the method.",
    ),
    span(
        "http.server.request",
        Kind::Server,
        "",
        "A request to the HTTP listener of the plugins, in the trace of the caller if it sent a `traceparent`. Its name at the collector is the method.",
    ),
    span(
        "minecraft.backup",
        Kind::Internal,
        "",
        "A backup, from the save before it to the end of the copy.",
    ),
    span(
        "minecraft.command.execute",
        Kind::Internal,
        "",
        "A command of a player, the console, RCON or a sign.",
    ),
    span(
        "minecraft.save",
        Kind::Internal,
        "",
        "A save of everything: on request, before a backup and at the stop.",
    ),
    span(
        "minecraft.server.start",
        Kind::Internal,
        "",
        "The start, up to the open port.",
    ),
    span(
        "minecraft.server.stop",
        Kind::Internal,
        "",
        "The stop, with the last save.",
    ),
    TICK,
    span(
        "minecraft.tick.events",
        Kind::Internal,
        "minecraft.tick",
        "The events of the tick and the plugins that handle them.",
    ),
    span(
        "minecraft.tick.prepare",
        Kind::Internal,
        "minecraft.tick",
        "What clients did, and the active sections of the worlds.",
    ),
    span(
        "minecraft.tick.save",
        Kind::Internal,
        "minecraft.tick",
        "The periodic saves and the backup.",
    ),
    span(
        "minecraft.tick.send",
        Kind::Internal,
        "minecraft.tick",
        "The requests of the plugins, and what the clients are told.",
    ),
    span(
        "minecraft.tick.systems",
        Kind::Internal,
        "minecraft.tick",
        "The systems of the plugins.",
    ),
    span(
        "minecraft.tick.worlds",
        Kind::Internal,
        "minecraft.tick",
        "The worlds: chunks, blocks, entities and weather.",
    ),
    span(
        "player.join",
        Kind::Server,
        "player.login",
        "The join of a player of a proxy on a game instance, up to where the kernel has them: with a service instance, the wait for their data.",
    ),
    span(
        "player.login",
        Kind::Server,
        "",
        "A login, from the handshake to the proof of who the player is.",
    ),
    span(
        "player.login.decide",
        Kind::Server,
        "player.login",
        "The answer of a game instance to a login of a proxy, which its plugins decide.",
    ),
    span(
        "plugin.call",
        Kind::Internal,
        "minecraft.tick",
        "One tick call of one copy of a plugin.",
    ),
    span(
        "plugin.load",
        Kind::Internal,
        "minecraft.server.start",
        "The start of one plugin.",
    ),
    span(
        "plugin.operation",
        Kind::Internal,
        "plugin.call",
        "An operation of a plugin's own, by `orewyn::telemetry`. Its name at the collector is the plugin's namespace and the name that the plugin gave it, such as `acme.arena.round.start`. In a job it is the root of a trace.",
    ),
    span(
        "plugin.reload",
        Kind::Internal,
        "",
        "A reload between two ticks.",
    ),
];

/// The span with this name.
#[must_use]
pub fn find(name: &str) -> Option<&'static Span> {
    ALL.iter().find(|s| s.name == name)
}

/// Marks `span` as failed with a class of failure, if there is one.
pub fn failed(span: &tracing::Span, error: Option<&str>) {
    if let Some(class) = error {
        span.record("error.type", class);
        span.record("otel.status_code", "ERROR");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_are_sorted_and_their_parents_exist() {
        assert!(ALL.is_sorted_by(|a, b| a.name < b.name));
        for s in ALL {
            assert!(
                s.parent.is_empty() || find(s.parent).is_some(),
                "{}",
                s.name
            );
        }
    }
}
