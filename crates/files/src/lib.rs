//! `files`: everything that puts bytes on disk, shared by every `ingest-*` crate.
//!
//! - [`download`]: fetch one file over HTTPS from an allowed host, only if it changed.
//! - [`api`]: call a JSON API (Meta's Graph API) with a token that never goes in the URL.
//! - [`extract`]: unzip it with zip-bomb and path checks.
//! - [`safe_fs`]: the only place allowed to write, rename or delete (enforced by `clippy.toml`).
//! - [`data_root`]: where the data folder is.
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
