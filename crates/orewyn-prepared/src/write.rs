//! Writing the file, so that instances that share a folder can write it at once.

use std::io::{self, Write as _};
use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::{Identity, MAGIC, MAX_FILE, MAX_SECTIONS};

/// Writes the file at `path` with these sections, each a name and its bytes. It is written to
/// a temporary file of its own name and renamed over `path`, so a reader sees the old file or
/// a whole new one, also when several instances write at once. The folder must exist.
///
/// # Errors
///
/// The file would be over the limits, or cannot be written.
pub fn write(path: &Path, identity: &Identity<'_>, sections: &[(&str, &[u8])]) -> io::Result<()> {
    let bytes = encode(identity, sections)?;
    let folder = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut builder = tempfile::Builder::new();
    builder.prefix("prepared.").suffix(".tmp");
    // Others read it as they read the files that it comes from; the umask still applies.
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644));
    let mut file = builder.tempfile_in(folder)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

fn encode(identity: &Identity<'_>, sections: &[(&str, &[u8])]) -> io::Result<Vec<u8>> {
    let too_large = || io::Error::new(io::ErrorKind::InvalidInput, "over the limits of the file");
    let mut out = MAGIC.to_vec();
    let text = |out: &mut Vec<u8>, text: &str| {
        let length = u16::try_from(text.len()).map_err(io::Error::other)?;
        out.extend_from_slice(&length.to_le_bytes());
        out.extend_from_slice(text.as_bytes());
        io::Result::Ok(())
    };
    for part in [identity.version, identity.extraction, identity.code] {
        text(&mut out, part)?;
    }
    let count = u16::try_from(sections.len()).map_err(io::Error::other)?;
    if count > MAX_SECTIONS {
        return Err(too_large());
    }
    out.extend_from_slice(&count.to_le_bytes());
    for (name, bytes) in sections {
        text(&mut out, name)?;
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&Sha256::digest(bytes));
    }
    for (_, bytes) in sections {
        out.extend_from_slice(bytes);
    }
    if out.len() as u64 > MAX_FILE {
        return Err(too_large());
    }
    Ok(out)
}
