//! The names that a plugin is told something by.

/// The longest one.
const MAX_NAME: usize = 256;

pub(in crate::kernel::worlds) fn checked_name(name: &str) -> Result<(), String> {
    if name.len() > MAX_NAME {
        return Err(format!("a name is at most {MAX_NAME} bytes"));
    }
    Ok(())
}
