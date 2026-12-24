//! Changing the packages of a staged directory while an instance runs.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test setup fails loudly"
)]

use super::plugins::{Dir, built};

impl Dir {
    /// Writes a package into the directory, replacing the file of that name,
    /// as an editor or a deploy script would: a new file renamed over the old.
    pub fn put(&mut self, file: &str, krate: &str, manifests: &[String]) {
        for m in manifests {
            let m = orewyn::plugin::Manifest::parse(m).expect("test manifest is valid");
            let id = m.id.to_string();
            let asks: Vec<String> = m.permissions.request.iter().cloned().collect();
            match self.requested.iter_mut().find(|(r, _)| *r == id) {
                Some((_, known)) => {
                    for a in asks {
                        if !known.contains(&a) {
                            known.push(a);
                        }
                    }
                }
                None => self.requested.push((id, asks)),
            }
        }
        let bytes = orewyn::plugin::wasm_with_manifests(&built(krate), &manifests.join("\n---\n"));
        let tmp = self.path.join(format!(".{file}.tmp"));
        std::fs::write(&tmp, bytes).unwrap();
        std::fs::rename(&tmp, self.path.join(file)).unwrap();
    }

    /// Deletes a package.
    pub fn delete(&self, file: &str) {
        std::fs::remove_file(self.path.join(file)).unwrap();
    }
}
