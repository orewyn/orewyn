# i1144. The service storage contract carries records as MessagePack

Status: superseded by [i1175](i1175-only-generation-is-a-plugin-engine-contract.md)

## Context

The native `ServiceStorage` trait has `claim`, `release` and `keys` ([ADR i1093](i1093-the-service-hands-a-key-to-one-instance.md)), and `orewyn:service-storage` must have them too. Two of them answer what a contract has no type for, a list of strings and a choice of two records, and `claim` takes a predicate, which cannot cross a contract.

## Decision

- `keys` and `claim` answer `list<u8>` in MessagePack with named fields, the encoding of the link messages. The WIT comment states each shape.
- The predicate of `claim` is a name, `gone`: the one holder whose hold may be taken over, or empty. A caller claims with none, and if the answer is `Held` and it knows that the holder is gone, claims again with that name. The hold moves only if the holder is still that one.
- A test fails when the trait has a call that the contract lacks.

## Alternatives

- **Records, variants and `list<string>` in the contract types.** Every part of the contract generator and of the dynamic values would grow for one contract that no plugin implements.

## Consequences

- A provider that is not native decodes nothing for these calls but encodes two MessagePack answers.
- The test compares names only, not parameters.
