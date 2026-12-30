# ADR-3174. A mob's mind turns the heads of the Wither by a field of its action

## Context

A client turns each head of the Wither to the entity that its data names by network ID. [ADR-2881](ADR-2881-a-mob-s-mind-points-its-beam-or-tongue.md) says that another pointer of vanilla needs a field and a value of its own. The Wither has three pointers at once.

## Decision

`MobAction` has a field `heads` of three `MobTarget`: the middle head, the right head and the left head. The instance resolves each UUID and writes the data of the Wither with the metadata value of the guardian's beam, which also takes the network ID as it is. The values are not saved with the mob.

## Consequences

The heads only look; whom the Wither attacks and what each head shoots are the plugin's. A list of pointers on every action is not needed: no other vanilla mob has more than one.
