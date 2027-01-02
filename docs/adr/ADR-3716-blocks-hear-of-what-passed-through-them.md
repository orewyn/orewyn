# ADR-3716. Blocks hear of what passed through them in a tick

## Context

Issue #3716: blocks heard only of the entities in them at the end of a tick, so a fast one crossed a wire or a lily pad unheard. The bytecode of vanilla 26.4.1 shows that `checkInsideBlocks` walks the movement, and that pressure plates, buttons and detector rails then look again for what is in them, while tripwire, big dripleaf and lily pad act on the entity that passed.

## Decision

The look after the entities moved sweeps each box in a straight line from the last look. A block on the way hears of the entity, which counts for `entities-on` until the next look, except on pressure plates, buttons and detector rails. A boat breaks the lily pads on its way. A teleport forgets the last look, and a way of more than 16 blocks along an axis is not swept.

## Consequences

The line does not follow each move axis by axis as vanilla does. A player who plugins watch for steps passes a wire without tripping it. A plugin that claims a plate, button or detector rail does not hear of what only passed.
