//! Words and their forms. A theme term's word matches itself, its plural and its feminine
//! (`evangélico`: `evangélicos`, `evangélica`, `evangélicas`), whichever form the list wrote. No
//! stemmer (decided 2026-12-11): a stemmer also joined derived words (`trabalhador` with every
//! `trabalho`, `milei` with `mil`).
//!
//! # What this file does, function by function
//!
//! 1. [`words_in`]: a text → its words, uppercase, accents folded (`Ação!` → `ACAO`).
//! 2. [`forms_of`]: a term's word → every form it matches.
//!    1. [`bases_of`]: the word, its singular and its masculine, guessed from its ending.
//!       - [`singulars_of`]: the singulars a plural ending can come from.
//!    2. [`inflections_of`]: a base, its plurals, its feminines and their plurals.
//!       - [`plurals_of`]: the plurals of a singular.
//!       - [`feminines_of`]: the feminines of a masculine.
//!       - [`replace_ending`]: a word with its ending swapped.
//!
//! Words are folded before the rules, so the rules see `ACAO`, not `ação`: `papel` → `PAPEIS` meets
//! `papéis`. The guesses can make words that don't exist (`FAMILIO`); those never match a text, so
//! they cost nothing. Words with digits (`8`) match only themselves.

use std::collections::BTreeSet;

use tables::name_text::normalize;

/// The words of `text`: runs of letters and digits, uppercase, accents folded.
pub fn words_in(text: &str) -> Vec<String> {
    normalize(text)
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Every form `word` (already folded) matches: from each of its bases, the base and its inflections.
pub fn forms_of(word: &str) -> BTreeSet<String> {
    if !word.chars().all(|character| character.is_ascii_alphabetic()) {
        return BTreeSet::from([word.to_owned()]);
    }
    bases_of(word)
        .iter()
        .flat_map(|base| inflections_of(base))
        .collect()
}

/// The word, the singulars its ending allows, and the masculine of `-ORA` (`TRABALHADORAS` →
/// `TRABALHADORA`, `TRABALHADOR`). Other feminines aren't turned back: `-A` → `-O` would join `CASA`
/// with `CASO`, so a term written in the feminine matches the feminine forms only.
fn bases_of(word: &str) -> BTreeSet<String> {
    let mut bases = BTreeSet::from([word.to_owned()]);
    bases.extend(singulars_of(word));
    let masculines: Vec<String> = bases
        .iter()
        .filter_map(|base| replace_ending(base, "ORA", "OR"))
        .collect();
    bases.extend(masculines);
    bases
}

/// The singulars a plural ending can come from: `-ÕES/-ÃOS` → `-ÃO`, `-AIS` → `-AL`, `-EIS` → `-EL` or
/// `-IL`, `-OIS` → `-OL`, `-UIS` → `-UL`, `-NS` → `-M`, `-RES/-ZES/-SES` → without `-ES`, `-S` → without
/// it. Not `-ÃES` → `-ÃO` (`MÃES` would match `MÃO`).
fn singulars_of(word: &str) -> Vec<String> {
    let endings = [
        ("OES", "AO"),
        ("AOS", "AO"),
        ("AIS", "AL"),
        ("EIS", "EL"),
        ("EIS", "IL"),
        ("OIS", "OL"),
        ("UIS", "UL"),
        ("NS", "M"),
        ("RES", "R"),
        ("ZES", "Z"),
        ("SES", "S"),
        ("S", ""),
    ];
    endings
        .into_iter()
        .filter_map(|(plural, singular)| replace_ending(word, plural, singular))
        .filter(|singular| singular.len() > 1)
        .collect()
}

/// The base, its plurals, its feminines, and the feminines' plurals.
fn inflections_of(base: &str) -> Vec<String> {
    let mut forms = vec![base.to_owned()];
    forms.extend(plurals_of(base));
    for feminine in feminines_of(base) {
        forms.extend(plurals_of(&feminine));
        forms.push(feminine);
    }
    forms
}

/// `-ÃO` → `-ÕES`, `-ÃES`, `-ÃOS`; a vowel → `+S`; `-R/-Z/-S` → `+ES`; `-AL/-EL/-OL/-UL` → `-AIS`...;
/// `-IL` → `-IS`, `-EIS`; `-M` → `-NS`. (`-L` → `-IS` also makes `FUZIIS` from `FUZIL`: never in a text.)
fn plurals_of(singular: &str) -> Vec<String> {
    let mut plurals = Vec::new();
    for (ending, plural_ending) in [
        ("AO", "OES"),
        ("AO", "AES"),
        ("L", "IS"),
        ("IL", "IS"),
        ("IL", "EIS"),
        ("M", "NS"),
    ] {
        plurals.extend(replace_ending(singular, ending, plural_ending));
    }
    match singular.chars().last() {
        Some('A' | 'E' | 'I' | 'O' | 'U') => plurals.push(format!("{singular}S")),
        Some('R' | 'Z' | 'S') => plurals.push(format!("{singular}ES")),
        _ => {}
    }
    plurals
}

/// `-O` → `-A` (not `-ÃO`); `-OR` → `-ORA`; `-ÃO` → `-Ã`, `-ONA`, `-OA`; `-ÊS` → `-ESA`.
fn feminines_of(masculine: &str) -> Vec<String> {
    let mut feminines = Vec::new();
    if !masculine.ends_with("AO") {
        feminines.extend(replace_ending(masculine, "O", "A"));
    }
    for (ending, feminine_ending) in [
        ("OR", "ORA"),
        ("AO", "A"),
        ("AO", "ONA"),
        ("AO", "OA"),
        ("ES", "ESA"),
    ] {
        feminines.extend(replace_ending(masculine, ending, feminine_ending));
    }
    feminines
}

/// `word` with `ending` replaced by `new_ending`, when it ends that way and keeps a letter before.
fn replace_ending(word: &str, ending: &str, new_ending: &str) -> Option<String> {
    let start = word.strip_suffix(ending).filter(|start| !start.is_empty())?;
    Some(format!("{start}{new_ending}"))
}
