//! What one `ads_archive` request searches: some pages (step 9b), or a candidate's name (step 11c).
//!
//! # What this file does, function by function
//!
//! 1. [`page_searches`]: the pages to fetch, in requests of up to 10 pages.
//! 2. [`AdSearch::request_record`]: what the request asks, saved with each answer.
//! 3. [`AdSearch::search_parameters`]: the URL parameters that say what is searched.
//!
//! # Searching by name
//!
//! `search_terms` looks for the words in the ads (Meta doesn't list every field it searches; the
//! ad's text at least). `KEYWORD_EXACT_PHRASE` asks for the whole name together, so `FLAVIO
//! BOLSONARO` doesn't match an ad that only says `BOLSONARO`. An ad found this way **mentions** the
//! candidate, for or against: it is never counted as the candidate's own ad.

use serde_json::{Value, json};

use super::{FIELDS, Sample};

/// `search_page_ids` takes at most 10 pages per request.
const PAGES_PER_REQUEST: usize = 10;
/// The whole name, its words together and in order.
const NAME_SEARCH_TYPE: &str = "KEYWORD_EXACT_PHRASE";

/// One request's search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdSearch {
    /// Every ad of these pages (at most [`PAGES_PER_REQUEST`]).
    Pages(Vec<u64>),
    /// Every ad whose text has the candidate's ballot name (`LULA`, `FLAVIO BOLSONARO`).
    CandidateName { candidate_id: u64, ballot_name: String },
}

/// The pages to fetch, as one search per [`PAGES_PER_REQUEST`] pages.
pub fn page_searches(page_ids: &[u64]) -> Vec<AdSearch> {
    page_ids
        .chunks(PAGES_PER_REQUEST)
        .map(|request_pages| AdSearch::Pages(request_pages.to_vec()))
        .collect()
}

impl AdSearch {
    /// What the request asks, as saved with each answer (with its `after` cursor added). A name
    /// search also saves which candidate it was for, so the tables can say whose name was found.
    pub(super) fn request_record(&self, sample: &Sample) -> Value {
        let mut record = json!({
            "ad_delivery_date_min": sample.delivery_date_min,
            "ad_delivery_date_max": sample.delivery_date_max,
            "fields": FIELDS,
        });
        match self {
            Self::Pages(page_ids) => record["search_page_ids"] = json!(page_ids),
            Self::CandidateName {
                candidate_id,
                ballot_name,
            } => {
                record["search_terms"] = json!(ballot_name);
                record["search_type"] = json!(NAME_SEARCH_TYPE);
                record["searched_candidate_id"] = json!(candidate_id);
            }
        }
        record
    }

    /// `search_page_ids=[1,2]`, or `search_terms=<name>` and `search_type`.
    pub(super) fn search_parameters(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::Pages(page_ids) => {
                let page_list = page_ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
                vec![("search_page_ids", format!("[{page_list}]"))]
            }
            Self::CandidateName { ballot_name, .. } => vec![
                ("search_terms", ballot_name.clone()),
                ("search_type", NAME_SEARCH_TYPE.to_owned()),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::PRESIDENT_ROUND_2;
    use super::*;

    #[test]
    fn pages_go_ten_per_request() {
        let page_ids: Vec<u64> = (1..=23).collect();
        let searches = page_searches(&page_ids);
        assert_eq!(searches.len(), 3);
        assert_eq!(searches[2], AdSearch::Pages(vec![21, 22, 23]));
    }

    #[test]
    fn a_name_search_records_whose_name_it_was() {
        let search = AdSearch::CandidateName {
            candidate_id: 280_002_542_548,
            ballot_name: "LULA".to_owned(),
        };
        let record = search.request_record(&PRESIDENT_ROUND_2);
        assert_eq!(record["search_terms"], "LULA");
        assert_eq!(record["searched_candidate_id"], 280_002_542_548_u64);
        assert!(record.get("search_page_ids").is_none());
    }
}
