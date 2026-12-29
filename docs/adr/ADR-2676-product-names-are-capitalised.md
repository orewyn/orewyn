# ADR-2676. Product names are capitalised in prose

## Context

The name was written "orewyn", in lower case everywhere. The owner asked that Orewyn and the products around it start with a capital wherever a person reads them, the wordmarks included.

## Decision

A product name starts with a capital in prose, headings, titles, wordmarks and text that a player or an admin sees. Identifiers stay in lower case: commands, crates, packages, repositories, paths, URLs, config keys, plugin IDs and code. The check step "coding standards" refuses a lower-case product name in Markdown prose outside code, links, URLs and HTML tags, and still refuses the old name in every tracked file.

## Consequences

- Records that are already on main keep the old spelling, so the check skips `docs/adr/`.
- The check reads Markdown only. A lower-case name in a comment or a message is found in review.
- "lintel" and "mortise" are also carpentry words. In prose they are refused, so another word has to be used.
- The name of the cluster CA stays "orewyn cluster CA": a certificate is issued under the name that its CA already has.
- The default MOTD and the brand that a client shows are now "Orewyn". A config file that states its MOTD keeps it.
