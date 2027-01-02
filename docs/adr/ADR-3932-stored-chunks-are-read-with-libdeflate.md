# ADR-3932. Stored chunks are read with libdeflate

## Context

Reading a region file inflates every chunk, and a streaming decoder takes about twice the time of libdeflate for it. The storage crate already builds libdeflate to save chunks ([ADR-0713](ADR-0713-chunks-are-saved-with-libdeflate.md)).

## Decision

Region files inflate zlib and gzip chunks with libdeflate, with one decompressor and one buffer for each thread. The buffer doubles until the chunk fits, up to the limit for one chunk. No size that the data states is believed. flate2 still writes gzip chunks.

## Consequences

A chunk that does not fit the buffer is inflated again from its start. A thread keeps a buffer of at most 4 MiB, and a larger chunk takes its buffer with it.
