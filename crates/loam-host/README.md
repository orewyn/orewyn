# loam-host

Purpose: the Wasmtime host. It loads packages from the plugin folder, links each plugin copy with the imports its approved permissions grant, enforces time limits and memory quotas, and recovers from traps. It implements the kernel's `PluginInstance` trait.

Public API: `boot`, `HostLimits`.

Must not depend on: `loam-protocol`, `loam-edge`.
