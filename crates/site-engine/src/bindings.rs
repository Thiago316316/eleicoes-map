//! The calls the page makes, through `wasm-bindgen` (built only for `wasm32`). Each one only hands text to
//! a natively tested function and turns its error into a JS error.
//!
//! # What this file does, function by function
//!
//! 1. [`CandidateTimeline::new`]: `new CandidateTimeline(fileText, settingsText)` → [`Timeline::from_json`].
//! 2. [`CandidateTimeline::day_view`]: `timeline.day_view(queryText)` → [`Timeline::day_view_json`].

use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use crate::Timeline;

/// One candidate's timeline, kept in the module's memory while the candidate is shown.
#[wasm_bindgen]
pub struct CandidateTimeline {
    timeline: Timeline,
}

#[wasm_bindgen]
impl CandidateTimeline {
    /// Reads the candidate's file and `settings.json` (both as text).
    #[wasm_bindgen(constructor)]
    pub fn new(candidate_file: &str, settings: &str) -> Result<CandidateTimeline, JsError> {
        let timeline = Timeline::from_json(candidate_file, settings).map_err(|error| JsError::new(&error))?;
        Ok(Self { timeline })
    }

    /// The day's view as JSON, for a query as JSON (`docs/site_data.md` §9).
    pub fn day_view(&self, query: &str) -> Result<String, JsError> {
        self.timeline
            .day_view_json(query)
            .map_err(|error| JsError::new(&error))
    }
}
