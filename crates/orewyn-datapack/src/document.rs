//! A file of the data that is kept as the text that it was read from.

use serde_json::Value;

/// One recipe file. It is kept as text and read again when the recipes are built, because the
/// trees of all recipe files take many times the memory of their text.
#[derive(Debug)]
pub struct Document {
    /// What the file says, which was read as JSON once.
    pub text: Box<str>,
    /// Whether a pack gave it. A reader leaves out one of these that it cannot read.
    pub pack: bool,
}

impl Document {
    /// What the file says.
    ///
    /// # Errors
    ///
    /// When `text` is no JSON, which a file that was read is not.
    pub fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_str(&self.text)
    }
}

/// The JSON of a file, and the text that it was read from.
pub(crate) fn read(bytes: Vec<u8>) -> Result<(Value, Box<str>), String> {
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    let json = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok((json, text.into_boxed_str()))
}
