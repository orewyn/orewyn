# ADR-0720. The tags and recipes of packs are merged once, and a bad entry costs only its file

## Context

Block behaviour, loot, advancements, commands, spawning, plugin queries and the client all read tags ([ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md)). Vanilla drops a whole tag when one of its required entries does not exist, which would take a tag that the core needs away with one typo in a pack.

## Decision

At the start the instance merges the tags and recipes of the vanilla data and of the packs once, and hands that one value to every reader. A tag file of a pack that names a required entry that does not exist is left out as a whole, and the files below it stay, unless it says `replace`. A nested tag that does not exist, or that includes itself, is left out of the tag that names it.

## Consequences

- Unlike vanilla, one bad file does not empty a tag.
- A new reader of tags takes them from the merged value and never reads tag files itself.
- What the extraction computes with tags, such as the path and spawn reports, and what the code names itself stay vanilla's.
