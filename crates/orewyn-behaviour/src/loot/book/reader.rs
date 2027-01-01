//! Where a book takes the files of its tables from.

use std::fmt;
use std::path::PathBuf;

use orewyn_shared::world::loot::Refused;

use super::Book;
use crate::vanilla::loot::files::LootFiles;

type Read = dyn Fn() -> Result<LootFiles, Refused> + Send + Sync;

pub(super) struct Reader(Box<Read>);

impl Reader {
    pub(super) fn new(
        read: impl Fn() -> Result<LootFiles, Refused> + Send + Sync + 'static,
    ) -> Self {
        Self(Box::new(read))
    }

    /// The files of `vanilla_dir`.
    pub(super) fn of_folder(vanilla_dir: PathBuf) -> Self {
        Self::new(move || LootFiles::read(&vanilla_dir).map_err(|e| e.to_string()))
    }

    pub(super) fn read(&self) -> Result<LootFiles, Refused> {
        (self.0)()
    }
}

impl fmt::Debug for Reader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Reader")
    }
}

impl Book {
    /// The same with the files that `read` gives, each time the tables are made, instead
    /// of those of the folder.
    #[must_use]
    pub fn with_files(
        mut self,
        read: impl Fn() -> Result<LootFiles, Refused> + Send + Sync + 'static,
    ) -> Self {
        self.reader = Reader::new(read);
        self
    }
}
