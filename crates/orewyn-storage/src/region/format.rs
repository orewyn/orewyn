//! A region file format: the name of its files and how one is opened
//! ([ADR-0718](../../../../docs/adr/ADR-0718-a-region-format-is-a-value-that-the-caller-hands-over.md)).

use std::path::Path;

use super::{RegionContainer, RegionError};

/// The chunks on one side of a region.
pub const REGION_CHUNKS: i32 = 32;

/// The file name extensions of every region format. A folder that holds files of another
/// format than the one it is read with is refused, also when that format is not linked.
pub const REGION_EXTENSIONS: [&str; 2] = ["mca", "linear"];

/// How a region file is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// To be written; a missing file is created.
    Create,
    /// To be written.
    Write,
    /// To be read only: nothing is written.
    ReadOnly,
}

/// Opens the region file at a path.
pub type OpenRegion = fn(&Path, Access) -> Result<Box<dyn RegionContainer>, RegionError>;

/// A format of region files. Each format crate states its own as a constant.
#[derive(Debug, Clone, Copy)]
pub struct RegionFormat {
    /// The file name extension, one of [`REGION_EXTENSIONS`].
    pub extension: &'static str,
    /// Each write rewrites the whole file, so a save hands it all of its chunks at once.
    pub rewrites_whole: bool,
    /// The caller compresses each chunk before it hands it over, with no hold on the file
    /// ([`RegionContainer::write_packed`]). Without it, the file compresses for itself.
    pub takes_packed: bool,
    /// Opens a file of this format.
    pub open: OpenRegion,
}

impl RegionFormat {
    /// The region coordinates that a file name of this format gives.
    #[must_use]
    pub fn region_key(&self, name: &str) -> Option<(i32, i32)> {
        region_key(name, self.extension)
    }

    /// The file name of a region.
    #[must_use]
    pub fn file_name(&self, (x, z): (i32, i32)) -> String {
        format!("r.{x}.{z}.{}", self.extension)
    }

    /// Whether the extension of `path` is that of this format.
    #[must_use]
    pub fn names(&self, path: &Path) -> bool {
        path.extension().is_some_and(|e| e == self.extension)
    }
}

/// The region coordinates that the file name `r.<x>.<z>.<extension>` gives.
#[must_use]
pub fn region_key(name: &str, extension: &str) -> Option<(i32, i32)> {
    let rest = name
        .strip_prefix("r.")?
        .strip_suffix(extension)?
        .strip_suffix('.')?;
    let (x, z) = rest.split_once('.')?;
    Some((x.parse().ok()?, z.parse().ok()?))
}
