//! Tests of `site_themes.rs`: labels and terms from a small themes file, and the project's own file.
#![allow(clippy::disallowed_methods)] // the test reads the file it made in a temporary folder

use serde_json::{Value, json};

use super::*;

/// A themes file with one bubble, one theme with a description and one without, and an ignored phrase.
const THEMES_TEXT: &str = r#"
ignored = ["fe brasil"]

[bubbles.leftist]
label = "Esquerda"
description = "À esquerda."

[themes.workers]
label = "Trabalhadores"
description = "Trabalho."
leftist = ["trabalhador", "salário mínimo"]

[themes.religion]
label = "Religião"
unlabeled = ["fé"]
"#;

#[test]
fn the_labels_and_every_term_in_the_engine_order() {
    let temporary_folder = tempfile::tempdir().unwrap();
    let root = temporary_folder.path().canonicalize().unwrap();
    let themes_path = root.join("themes.toml");
    std::fs::write(&themes_path, THEMES_TEXT).unwrap();
    let terms = crate::theme_lists::read_theme_lists(&themes_path).unwrap();
    assert_eq!(write_site_themes(&root, &themes_path, &terms).unwrap(), 4);
    let written: Value =
        serde_json::from_slice(&std::fs::read(root.join(SITE_THEMES_FILE)).unwrap()).unwrap();
    let expected = json!({
        "version": 1,
        "themes": {
            "religion": { "label": "Religião", "description": null },
            "workers": { "label": "Trabalhadores", "description": "Trabalho." }
        },
        "bubbles": { "leftist": { "label": "Esquerda", "description": "À esquerda." } },
        "terms": [
            { "term": "fé", "themes": ["religion"], "bubble": "unlabeled" },
            { "term": "trabalhador", "themes": ["workers"], "bubble": "leftist" },
            { "term": "salário mínimo", "themes": ["workers"], "bubble": "leftist" },
            { "term": "fe brasil", "themes": [], "bubble": "ignored" }
        ]
    });
    assert_eq!(written, expected);
}

#[test]
fn a_theme_without_label_is_refused() {
    assert!(site_themes("[bubbles]\n[themes.workers]\nleftist = []\n", &[]).is_err());
}
