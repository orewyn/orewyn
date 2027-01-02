//! Plugin manifests, IDs, toggles, the dependency graph and permissions.
//!
//! Nothing here runs plugin code. The same types describe a WebAssembly
//! plugin (manifests in the `orewyn:manifest` custom section) and a native
//! plugin (a manifest compiled in)
//! ([ADR-0024](../../docs/adr/ADR-0024-manifest-in-a-custom-section.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

// The paths that `orewyn` gives these modules stay valid inside the crate.
use crate as plugin;

use orewyn_model::{model, toml_error};

mod band;
mod conflicts;
#[cfg(feature = "instance")]
pub mod contracts;
mod crate_manifest;
mod critical;
mod data;
mod error;
mod events;
mod files;
mod graph;
pub mod host_contracts;
mod id;
mod imports;
#[cfg(feature = "instance")]
pub mod logs;
mod manifest;
mod parts;
mod permissions;
mod report;
mod section;
mod toggles;
mod visible;

pub use band::Band;
pub use conflicts::{block_conflicts, event_conflicts, field_conflicts, weather_conflicts};
pub use crate_manifest::documents_from_orewyn_toml;
pub use critical::critical;
pub use data::{
    DATA_SECTION, DataFiles, MAX_DATA, MAX_DATA_FILES, REGISTRY_WRITE, add_data,
    files_from_section, wasm_with_data,
};
pub use error::{GraphError, ManifestError};
pub use events::{
    CANCEL, DecisionKind, EventDef, FieldDef, FieldType, HOST_COMPONENTS, MergeRule, PLAYERS_READ,
    SIDECARS, Sidecar, Timeout, host_events, parse_sidecar, read_only_calls,
};
pub use files::{FILE_PATH_RULE, valid_file_path};
pub use graph::{ContractCatalog, Disabled, Resolved, resolve};
pub use id::PluginId;
pub use imports::import_problems;
pub use manifest::{
    BlockHook, CallLimits, CommandDecl, CommandSyntax, ComponentDef, DatabaseRequest,
    ENGINE_CONTRACTS, EventSub, Expression, ItemClaim, MAX_HARD_DEADLINE_MS, MAX_MEMORY_MIB,
    Manifest, NamedPermission, PermissionPattern, Permissions, Query, Role, is_identifier,
    parse_version_loose,
};
pub use parts::{Part, Parts};
pub use permissions::{Approvals, WRITE_PREFIX, missing_approvals};
pub use report::{Problem, Report, conflict_report};
pub use section::{
    COMMANDS_SECTION, MANIFEST_SECTION, SEPARATOR, manifests_from_section, manifests_from_wasm,
    wasm_with_manifests,
};
pub use toggles::Toggles;
#[cfg(feature = "instance")]
pub use visible::visible;
