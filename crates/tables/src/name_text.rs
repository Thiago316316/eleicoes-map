//! Names as the tables compare them: in disclaimers (`ingest-ads`, step 9d) and in ad texts (the
//! engine's name search, step 12b).
//!
//! # What this file does, function by function
//!
//! 1. [`normalize`]: uppercase, plain Latin letters, one space between words.
//!    - [`is_combining_accent`]: an accent written as its own character after the letter.
//!    - [`fold_letter`]: an accented or Cyrillic capital → its plain Latin letter.

/// Uppercase, accents and Cyrillic look-alikes folded to plain Latin letters, and every
/// run of other characters (spaces, `–`, `|`, `'`...) turned into one space.
/// `"Eleição 2026 – D'Ávila"` -> `"ELEICAO 2026 D AVILA"`. An accent written apart from its
/// letter (`A` then U+0301, as some ad texts do) is dropped, not taken as a word break.
pub fn normalize(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    let mut separator_pending = false;
    for character in text.chars().flat_map(char::to_uppercase).map(fold_letter) {
        if is_combining_accent(character) {
            continue;
        }
        if character.is_ascii_alphanumeric() {
            if separator_pending && !normalized.is_empty() {
                normalized.push(' ');
            }
            separator_pending = false;
            normalized.push(character);
        } else {
            separator_pending = true;
        }
    }
    normalized
}

/// A combining diacritical mark (U+0300 to U+036F): the accent of the letter before it.
const fn is_combining_accent(character: char) -> bool {
    matches!(character, '\u{300}'..='\u{36F}')
}

/// An uppercase letter to its plain Latin form. Only the letters seen in Portuguese
/// names, plus the Cyrillic capitals drawn the same as a Latin one.
fn fold_letter(character: char) -> char {
    match character {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'Ç' => 'C',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ñ' => 'N',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ý' => 'Y',
        // Cyrillic: А В Е Ѕ І Ј К М Н О Р С Т Х У.
        'А' => 'A',
        'В' => 'B',
        'Е' => 'E',
        'Ѕ' => 'S',
        'І' => 'I',
        'Ј' => 'J',
        'К' => 'K',
        'М' => 'M',
        'Н' => 'H',
        'О' => 'O',
        'Р' => 'P',
        'С' => 'C',
        'Т' => 'T',
        'Х' => 'X',
        'У' => 'Y',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_folds_accents_cyrillic_and_separators() {
        assert_eq!(
            normalize("Eleição 2026 – D'Ávila | CNPJ"),
            "ELEICAO 2026 D AVILA CNPJ"
        );
        // Cyrillic А (U+0410) and О (U+041E) in "ELEICАО".
        assert_eq!(normalize("ELEIC\u{410}\u{41E} 2026"), "ELEICAO 2026");
        assert_eq!(normalize("  [DEPUTADO]  "), "DEPUTADO");
        // "FLÁVIO LEÃO" with each accent apart from its letter (U+0301, U+0303).
        assert_eq!(normalize("FLA\u{301}VIO LEA\u{303}O!"), "FLAVIO LEAO");
    }
}
