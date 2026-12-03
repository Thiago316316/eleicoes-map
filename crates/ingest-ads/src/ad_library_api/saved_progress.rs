//! What a stopped run left for one request in the `.part` folder, so the next run continues.
//!
//! # What this file does, function by function
//!
//! 1. [`saved_progress`]: nothing, finished, or unfinished from a cursor.
//!    1. [`saved_answer_paths`]: the request's `request_<n>_answer_<m>.json` files, in order.
//!       - [`answer_order`]: (request, answer) numbers of a file (also used by `ad_tables`).
//!    2. [`check_numbered_in_order`]: they are answers 1 to `<count>`, none missing.
//!    3. [`count_ads_and_read_last`]: the ads in all of them, and the last answer.
//!    4. [`check_same_request`]: the stopped run asked the same pages, dates and fields.
//!    5. [`progress_from_last_answer`]: the last answer's `next_after` says how it ended.
//!    - [`start_over_hint`]: how to start over, for every error here.
//! 2. [`answer_file_name`]: the file name of one answer, `request_01_answer_001.json` and on.

use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;

/// What a stopped run left for one request in the `.part` folder.
#[derive(Debug, PartialEq)]
pub(super) enum SavedProgress {
    Nothing,
    Finished {
        answers: usize,
        ads: usize,
    },
    /// `answers` saved, holding `ads`; the next one is asked from `cursor`.
    Unfinished {
        answers: usize,
        ads: usize,
        cursor: String,
    },
}

/// `request` is what this run asks (pages, dates, fields): a stopped run that asked something
/// else isn't mixed in.
pub(super) fn saved_progress(part: &Path, request_number: usize, request: &Value) -> Result<SavedProgress> {
    let answers = saved_answer_paths(part, request_number)?;
    let Some(last_path) = answers.last() else {
        return Ok(SavedProgress::Nothing);
    };
    check_numbered_in_order(part, request_number, &answers)?;
    let (ads, last) = count_ads_and_read_last(&answers)?;
    check_same_request(part, request_number, &last, request)?;
    progress_from_last_answer(part, &last, last_path, answers.len(), ads)
}

/// The `request_<n>_answer_*.json` files of one request in `part`, sorted.
fn saved_answer_paths(part: &Path, request_number: usize) -> Result<Vec<PathBuf>> {
    let prefix = format!("request_{request_number:02}_answer_");
    let mut answers: Vec<PathBuf> = fs::read_dir(part)
        .with_context(|| format!("reading {}", part.display()))?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<_, _>>()?;
    answers.retain(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(".json"))
    });
    answers.sort_by_key(|path| answer_order(path));
    Ok(answers)
}

/// Sorted, the last answer must be number `<count>`: then none is missing.
fn check_numbered_in_order(part: &Path, request_number: usize, answers: &[PathBuf]) -> Result<()> {
    ensure!(
        answers.last() == Some(&part.join(answer_file_name(request_number, answers.len()))),
        "request {request_number}: the answers are not numbered 1 to {}: {}",
        answers.len(),
        start_over_hint(part)
    );
    Ok(())
}

/// The number of ads in all the answers, and the last answer itself.
fn count_ads_and_read_last(answers: &[PathBuf]) -> Result<(usize, Value)> {
    let mut ads = 0;
    let mut last = Value::Null;
    for path in answers {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        last = serde_json::from_reader(BufReader::new(file))
            .with_context(|| format!("{} is not JSON", path.display()))?;
        ads += last.get("data").and_then(Value::as_array).map_or(0, Vec::len);
    }
    Ok((ads, last))
}

/// The saved `request`, without its `after` cursor, must be the one this run asks.
fn check_same_request(part: &Path, request_number: usize, last: &Value, request: &Value) -> Result<()> {
    let mut asked = last.get("request").cloned().unwrap_or(Value::Null);
    if let Some(asked) = asked.as_object_mut() {
        asked.remove("after");
    }
    ensure!(
        asked == *request,
        "request {request_number}: the unfinished fetch asked other pages, dates or fields: {}",
        start_over_hint(part)
    );
    Ok(())
}

/// `next_after` `null`: finished; a cursor: unfinished from there; missing: an error.
fn progress_from_last_answer(
    part: &Path,
    last: &Value,
    last_path: &Path,
    answer_count: usize,
    ads: usize,
) -> Result<SavedProgress> {
    Ok(match last.get("next_after") {
        Some(Value::Null) => SavedProgress::Finished {
            answers: answer_count,
            ads,
        },
        Some(Value::String(cursor)) => SavedProgress::Unfinished {
            answers: answer_count,
            ads,
            cursor: cursor.clone(),
        },
        _ => bail!(
            "{}: no `next_after` cursor to continue from: {}",
            last_path.display(),
            start_over_hint(part)
        ),
    })
}

/// `delete <part> to start over`.
fn start_over_hint(part: &Path) -> String {
    format!("delete {} to start over", part.display())
}

/// `request_01_answer_1000.json` → (1, 1000): the order the answers were asked in; `None` for a
/// file not named like an answer. Sort by this, not by name: past 999, name order is wrong
/// (`answer_1000` comes before `answer_101`; `LULA` passed 1,000 answers on 2026-12-02).
pub fn answer_order(path: &Path) -> Option<(usize, usize)> {
    let name = path.file_name()?.to_str()?;
    let (request, answer) = name
        .strip_prefix("request_")?
        .strip_suffix(".json")?
        .split_once("_answer_")?;
    Some((request.parse().ok()?, answer.parse().ok()?))
}

/// `request_01_answer_001.json`: three digits, four from answer 1,000 (see [`answer_order`]).
pub(super) fn answer_file_name(request_number: usize, answer_number: usize) -> String {
    format!("request_{request_number:02}_answer_{answer_number:03}.json")
}

#[cfg(test)]
mod tests {
    use files::safe_fs;
    use serde_json::json;

    use super::super::FIELDS;
    use super::*;

    /// What the tests' run asks in request 1.
    fn asked_request() -> Value {
        json!({"search_page_ids": [1, 2], "ad_delivery_date_min": "2026-01-01",
            "ad_delivery_date_max": "2026-11-25", "fields": FIELDS})
    }

    /// Saves answer `number` of request 1, asked from `after`, with two ads and `next` cursor.
    fn write_answer(root: &Path, number: usize, after: Value, next: Value) {
        let mut asked = asked_request();
        asked["after"] = after;
        let body = json!({"request": asked, "data": [{"id": "1"}, {"id": "2"}], "next_after": next});
        safe_fs::write_atomic(
            root,
            &root.join(answer_file_name(1, number)),
            body.to_string().as_bytes(),
        )
        .unwrap();
    }

    #[test]
    fn answers_sort_by_number_past_999() {
        let mut paths: Vec<PathBuf> = [1000, 101, 999, 2]
            .map(|number| PathBuf::from(answer_file_name(1, number)))
            .to_vec();
        paths.sort_by_key(|path| answer_order(path));
        let numbers: Vec<usize> = paths
            .iter()
            .filter_map(|path| answer_order(path).map(|(_, answer)| answer))
            .collect();
        assert_eq!(numbers, [2, 101, 999, 1000]);
        assert_eq!(answer_order(Path::new("notes.json")), None);
    }

    #[test]
    fn a_stopped_fetch_continues_from_the_saved_cursor() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        let progress = || saved_progress(&root, 1, &asked_request()).unwrap();
        assert_eq!(progress(), SavedProgress::Nothing);
        write_answer(&root, 1, Value::Null, json!("QVFI"));
        let unfinished = SavedProgress::Unfinished {
            answers: 1,
            ads: 2,
            cursor: "QVFI".to_owned(),
        };
        assert_eq!(progress(), unfinished);
        write_answer(&root, 2, json!("QVFI"), Value::Null);
        assert_eq!(progress(), SavedProgress::Finished { answers: 2, ads: 4 });
    }

    #[test]
    fn other_requests_and_other_dates_are_not_mixed() {
        let temporary_folder = tempfile::tempdir().unwrap();
        let root = temporary_folder.path().canonicalize().unwrap();
        write_answer(&root, 1, Value::Null, Value::Null);
        // Request 2 has nothing yet.
        assert_eq!(
            saved_progress(&root, 2, &asked_request()).unwrap(),
            SavedProgress::Nothing
        );
        let mut other_dates = asked_request();
        other_dates["ad_delivery_date_min"] = json!("2026-08-16");
        assert!(saved_progress(&root, 1, &other_dates).is_err());
    }
}
