//! Tests of [`super`]: extracting, reusing verified files, and refusing bad ZIPs.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use super::*;
use std::io::Write;
use zip::write::SimpleFileOptions;

fn make_zip(path: &Path, files: &[(&str, &[u8])]) {
    let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
    for (name, data) in files {
        writer.start_file(*name, SimpleFileOptions::default()).unwrap();
        writer.write_all(data).unwrap();
    }
    writer.finish().unwrap();
}

fn setup() -> (tempfile::TempDir, PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

#[test]
fn extracts_then_reuses_then_repairs_a_tampered_file() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("a.zip");
    make_zip(&zip, &[("x_BRASIL.csv", b"hello"), ("sub/y.csv", b"world")]);
    let extract_folder = root.join("a");

    let files = extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(fs::read(extract_folder.join("sub/y.csv")).unwrap(), b"world");

    // Same size, different content: the CRC32 check catches it.
    fs::write(extract_folder.join("x_BRASIL.csv"), b"HELLO").unwrap();
    extract(&root, &zip, &extract_folder, false, DEFAULT_LIMITS, |_| true).unwrap();
    assert_eq!(fs::read(extract_folder.join("x_BRASIL.csv")).unwrap(), b"hello");
}

#[test]
fn extracts_only_the_files_kept() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("a.zip");
    make_zip(&zip, &[("x_SP.csv", b"1"), ("x_BRASIL.csv", b"2")]);
    let extract_folder = root.join("a");
    let keep = |path: &Path| path.to_string_lossy().ends_with("_BRASIL.csv");
    let files = extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, keep).unwrap();
    assert_eq!(files, vec![extract_folder.join("x_BRASIL.csv")]);
    assert!(!extract_folder.join("x_SP.csv").exists());
}

#[test]
fn fresh_extract_removes_files_from_an_older_version() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("a.zip");
    let extract_folder = root.join("a");
    make_zip(&zip, &[("old.csv", b"1")]);
    extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
    make_zip(&zip, &[("new.csv", b"2")]);
    extract(&root, &zip, &extract_folder, true, DEFAULT_LIMITS, |_| true).unwrap();
    assert!(!extract_folder.join("old.csv").exists());
    assert!(extract_folder.join("new.csv").exists());
}

#[test]
fn rejects_path_traversal_without_writing_anything() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("a.zip");
    make_zip(&zip, &[("ok.csv", b"1"), ("../evil.csv", b"2")]);
    let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
    assert!(format!("{error:#}").contains("unsafe path"), "{error:#}");
    assert!(!root.join("a/ok.csv").exists(), "checked before writing");
    assert!(!root.join("evil.csv").exists());
}

#[test]
fn rejects_symlink_entries() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("a.zip");
    let mut writer = zip::ZipWriter::new(File::create(&zip).unwrap());
    writer
        .add_symlink("link.csv", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    writer.finish().unwrap();
    let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
    assert!(format!("{error:#}").contains("symlink"), "{error:#}");
}

#[test]
fn rejects_zip_bombs() {
    let (_temporary_folder, root) = setup();
    let zip = root.join("bomb.zip");
    // 8 MiB of zeros compresses about 1000:1.
    make_zip(&zip, &[("zeros.csv", &vec![0u8; 8 * 1024 * 1024])]);
    let error = extract(&root, &zip, &root.join("a"), true, DEFAULT_LIMITS, |_| true).unwrap_err();
    assert!(format!("{error:#}").contains("compresses"), "{error:#}");

    let small = Limits {
        max_total_bytes: 3,
        ..DEFAULT_LIMITS
    };
    make_zip(&zip, &[("a.csv", b"12"), ("b.csv", b"34")]);
    assert!(extract(&root, &zip, &root.join("a"), true, small, |_| true).is_err());

    let one_entry_only = Limits {
        max_entries: 1,
        ..DEFAULT_LIMITS
    };
    assert!(extract(&root, &zip, &root.join("a"), true, one_entry_only, |_| true).is_err());
}
