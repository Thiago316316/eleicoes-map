//! Tests of `safe_fs.rs`: symlinks refused, folders replaced only when complete, fetches not
//! restarted by accident.
#![allow(clippy::disallowed_methods)] // tests build fixtures in temporary folders

use super::*;

fn temporary_root() -> (tempfile::TempDir, std::path::PathBuf) {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    (temporary_folder, root)
}

#[test]
fn a_folder_is_replaced_only_when_the_new_one_is_complete() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let folder = root.join("raw/sample");
    create_dir_all(&root, &folder).unwrap();
    write_atomic(&root, &folder.join("old.json"), b"old").unwrap();

    // A run that fails half way: the old folder is untouched.
    let part = start_folder_replacement(&root, &folder).unwrap();
    write_atomic(&root, &part.join("new.json"), b"half").unwrap();
    assert!(folder.join("old.json").exists());

    // The next run starts from an empty .part and, once done, takes the old one's place.
    let part = start_folder_replacement(&root, &folder).unwrap();
    assert!(!part.join("new.json").exists());
    write_atomic(&root, &part.join("new.json"), b"new").unwrap();
    replace_folder(&root, &part, &folder).unwrap();
    assert!(folder.join("new.json").exists() && !folder.join("old.json").exists());
    assert!(!part.exists());
}

#[test]
fn an_unfinished_folder_is_kept_to_continue() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let folder = root.join("raw/sample");

    let (part, kept) = continue_folder_replacement(&root, &folder).unwrap();
    assert!(!kept);
    write_atomic(&root, &part.join("answer_001.json"), b"half").unwrap();
    // The run stopped; the next one finds what it saved.
    let (part, kept) = continue_folder_replacement(&root, &folder).unwrap();
    assert!(kept && part.join("answer_001.json").exists());
    replace_folder(&root, &part, &folder).unwrap();
    // Finished: the run after that starts from nothing.
    let (_, kept) = continue_folder_replacement(&root, &folder).unwrap();
    assert!(!kept);
}

#[test]
fn refuses_symlinked_folder_below_root() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("raw")).unwrap();

    let error = create_fresh(&root, &root.join("raw/file.csv")).unwrap_err();
    assert!(error.to_string().contains("symlink"), "{error:#}");
}

#[test]
fn replaces_a_symlinked_file_instead_of_writing_through_it() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let victim = root.join("victim.txt");
    fs::write(&victim, "keep me").unwrap();
    let link = root.join("dir/link.csv");
    fs::create_dir(root.join("dir")).unwrap();
    std::os::unix::fs::symlink(&victim, &link).unwrap();

    // The leaf being a symlink is caught by ensure_no_symlinks...
    assert!(create_fresh(&root, &link).is_err());
    // ...and the file it pointed to is untouched.
    assert_eq!(fs::read_to_string(&victim).unwrap(), "keep me");
}

#[test]
fn refuses_paths_outside_root() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    assert!(ensure_no_symlinks(&root, Path::new("/etc/passwd")).is_err());
}

#[test]
fn a_finished_fetch_starts_again_only_when_asked() {
    let (_temporary_folder, root) = temporary_root();
    let folder = root.join("raw/sample");
    // Nothing fetched yet: it may start.
    check_fetch_may_start(&folder, false).unwrap();
    // Finished, nothing to continue: refused, unless asked to refresh.
    create_dir_all(&root, &folder).unwrap();
    let error = check_fetch_may_start(&folder, false).unwrap_err();
    assert!(error.to_string().contains("--refresh"), "{error}");
    check_fetch_may_start(&folder, true).unwrap();
    // An unfinished fetch in `.part`: it may continue.
    create_dir_all(&root, &part_path(&folder)).unwrap();
    check_fetch_may_start(&folder, false).unwrap();
}

#[test]
fn room_is_made_for_a_file_another_program_writes() {
    let (_temporary_folder, root) = temporary_root();
    let tiles = root.join("tiles.pmtiles");
    // Nothing there is fine; an old file is removed.
    clear_for_external_writer(&root, &tiles).unwrap();
    write_atomic(&root, &tiles, b"old tiles").unwrap();
    clear_for_external_writer(&root, &tiles).unwrap();
    assert!(!tiles.exists());
}
