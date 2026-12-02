//! The SHA-256 of a download: computed while it is written, or later from the saved file.
//!
//! # What this file does, function by function
//!
//! 1. [`HashingWriter`]: a writer that passes bytes through while hashing and counting them.
//!    1. [`HashingWriter::new`]: wraps a writer (a file, or `io::sink()` to only hash).
//!    2. [`HashingWriter::write`]: writes, then hashes and counts what was written.
//!    3. [`HashingWriter::finish`]: gives back the writer, the hex SHA-256 and the byte count.
//! 2. [`sha256_file`]: the SHA-256 and size of a file on disk (to verify a local copy).

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

/// A writer that passes bytes through while computing their SHA-256 and count.
pub(super) struct HashingWriter<Inner> {
    inner: Inner,
    hasher: Sha256,
    bytes: u64,
}

impl<Inner: Write> HashingWriter<Inner> {
    pub(super) fn new(inner: Inner) -> Self {
        Self {
            inner,
            hasher: Sha256::new(),
            bytes: 0,
        }
    }

    /// Returns the inner writer, the hex SHA-256 and the byte count.
    pub(super) fn finish(self) -> (Inner, String, u64) {
        let hex = self
            .hasher
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        (self.inner, hex, self.bytes)
    }
}

impl<Inner: Write> Write for HashingWriter<Inner> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(bytes)?;
        self.hasher.update(&bytes[..written]);
        self.bytes += written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// The hex SHA-256 and the size of the file at `path`.
pub(super) fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let mut file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut hashing = HashingWriter::new(io::sink());
    io::copy(&mut file, &mut hashing).with_context(|| format!("reading {}", path.display()))?;
    let (_, sha256, bytes) = hashing.finish();
    Ok((sha256, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_known_value() {
        let mut hashing = HashingWriter::new(io::sink());
        hashing.write_all(b"abc").unwrap();
        let (_, hex, bytes) = hashing.finish();
        assert_eq!(bytes, 3);
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
