//! The Loam config file: TOML, parsed once into typed settings.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod create;
mod file;
mod keys;
mod settings;

pub use create::default_file_text;
pub use file::ConfigFile;
pub use keys::{KEYS, Key};
pub use settings::{Compression, Config, ConfigError, Mode};
