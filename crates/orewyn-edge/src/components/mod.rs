//! Item data components between vanilla's stored NBT and the packet types
//! ([ADR-0220](../../../../docs/adr/ADR-0220-component-codec-on-the-packet-types.md)).
//!
//! The instance keeps a stack's components as NBT in the form of vanilla's save codecs. The
//! packets have registry IDs and another layout. Each type here says both directions once:
//! [`form`], [`values`] and [`refs`] are the parts, [`kinds`] the structs and unions of the schema,
//! and [`table`] names every component. A variant of the schema that has no row does not
//! compile.

mod form;
mod kinds;
mod limits;
mod patch;
mod refs;
mod registries;
mod table;
mod values;

pub use patch::ComponentCodec;
