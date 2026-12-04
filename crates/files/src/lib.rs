//! `files`: everything that puts bytes on disk, shared by every `ingest-*` crate.
//!
//! # What this crate does, module by module
//!
//! 1. [`download`]: fetches one file over HTTPS from an allowed host, only if it changed.
//! 2. [`api`]: calls a JSON API (Meta's Graph API with a token that never goes in the URL,
//!    the IBGE's without one).
//! 3. [`extract`]: unzips with zip-bomb and path checks.
//! 4. [`safe_fs`]: the only place allowed to write, rename or delete (enforced by `clippy.toml`).
//! 5. [`data_root`] (this file): where the data folder is.
//!
//! Each security measure is tagged `#N` after docs/security_risc_to_evaluate.md.

pub mod api;
pub mod download;
pub mod extract;
pub mod safe_fs;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The data folder: `$ELEICOES_DATA_DIR` if set, otherwise `<workspace>/data`
/// (#9: doesn't depend on the directory the command is run from).
/// It may itself be a symlink; it is resolved once here and everything below
/// it must be real folders (see [`safe_fs`]).
pub fn data_root() -> Result<PathBuf> {
    let folder = match env::var_os("ELEICOES_DATA_DIR") {
        Some(configured) => PathBuf::from(configured),
        // This crate is `<workspace>/crates/files`.
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
    };
    // The one exception: creating the data root itself. safe_fs checks paths
    // *below* the root, so the root has to exist (and be resolved) first.
    #[allow(clippy::disallowed_methods)]
    fs::create_dir_all(&folder).with_context(|| format!("creating {}", folder.display()))?;
    folder
        .canonicalize()
        .with_context(|| format!("resolving {}", folder.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_root_is_a_resolved_folder() {
        let root = data_root().unwrap();
        assert!(root.is_absolute() && root.is_dir());
        assert_eq!(root, root.canonicalize().unwrap());
    }
}
