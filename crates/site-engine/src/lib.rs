//! site-engine: the page's WASM module (step 13c, `docs/ENGINE_MODEL.md` §3, step 4 SHOW). Given one
//! candidate's file and `settings.json`, it answers for a chosen day: which items exist by then, the posts'
//! views, likes and comments at that day (the growth curve), the sums for the cards, and the items ranked by
//! the chosen filter. The page's JS draws the answer.
//!
//! # What this crate does, file by file
//!
//! 1. [`candidate_data`]: the file and the settings → a [`Timeline`] ([`Timeline::from_json`]).
//! 2. [`day_view`]: a query → the day's numbers ([`Timeline::day_view_json`]).
//! 3. [`growth_curve`]: the curve, days and moments.
//! 4. `bindings` (only when built for `wasm32`): the two calls the page makes, through `wasm-bindgen`.
//!
//! # What it can do (security #12.8)
//!
//! Nothing but compute: no page access, no network, no files, no clock. It gets text from the page and
//! returns text. Built for `wasm32-unknown-unknown` (`just build-wasm`); tested natively (`just test`).

pub mod candidate_data;
pub mod day_view;
pub mod growth_curve;

#[cfg(target_arch = "wasm32")]
mod bindings;

pub use candidate_data::Timeline;

#[cfg(test)]
mod tests;
