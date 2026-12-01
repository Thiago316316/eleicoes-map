//! The four requests to the IBGE's tables API, and their raw answers.
//!
//! One host, a constant (security rule 1): `servicodados.ibge.gov.br`. No token. The answers go
//! through `files::api::get_public_json` (HTTPS, that host only, no redirects, timeouts, 50 MB).
//! Every part of the URL is written here: nothing from an answer goes into a request.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use files::{api, safe_fs};
use serde_json::Value;

const IBGE_API_HOST: &str = "servicodados.ibge.gov.br";

/// One request: which table, variables and categories, and the file its answer is saved in.
pub struct CensusRequest {
    /// File name under `data/raw/ibge/census_2022/`.
    pub name: &'static str,
    /// SIDRA table number.
    pub table: u32,
    /// Variable ids, `|`-separated.
    pub variables: &'static str,
    /// `classification[categories]`, `|`-separated: `all` or the ids to keep (the `Total` ones,
    /// to use only the total of a split we don't need, like race).
    pub classifications: &'static str,
}

/// People aged 15+ (950) by every religion (133), all ages (58: 95253) and literacy (59: 93024).
pub const RELIGION: CensusRequest = CensusRequest {
    name: "religion_10198",
    table: 10198,
    variables: "950",
    classifications: "133[all]|58[95253]|59[93024]",
};
/// Resident population (93) by household situation (1: total, urban, rural).
pub const HOUSEHOLD_SITUATION: CensusRequest = CensusRequest {
    name: "household_situation_9923",
    table: 9923,
    variables: "93",
    classifications: "1[all]",
};
/// Literacy rate of the 15+ (2513), totals of sex (2), race (86) and age (287).
pub const LITERACY: CensusRequest = CensusRequest {
    name: "literacy_9543",
    table: 9543,
    variables: "2513",
    classifications: "2[6794]|86[95251]|287[100362]",
};
/// Household income per person, mean (13431) and median (13534), totals of sex, race and age.
pub const INCOME: CensusRequest = CensusRequest {
    name: "income_10295",
    table: 10295,
    variables: "13431|13534",
    classifications: "2[6794]|86[95251]|58[95253]",
};

pub const REQUESTS: [&CensusRequest; 4] = [&RELIGION, &HOUSEHOLD_SITUATION, &LITERACY, &INCOME];

/// The saved answers, in the order of [`REQUESTS`].
pub struct Answers {
    pub bodies: Vec<Value>,
}

impl Answers {
    pub fn answer_to(&self, request: &CensusRequest) -> &Value {
        let index = REQUESTS
            .iter()
            .position(|known| known.name == request.name)
            .unwrap_or_default();
        &self.bodies[index]
    }
}

/// Asks for every answer not saved yet, then reads them all.
pub fn fetch_missing(root: &Path) -> Result<Answers> {
    let folder = root.join("raw/ibge/census_2022");
    safe_fs::create_dir_all(root, &folder)?;
    let mut bodies = Vec::new();
    for request in REQUESTS {
        let path = answer_path(&folder, request);
        if !path.exists() {
            let url = request_url(request);
            println!("asking {url}");
            let response = api::get_public_json(IBGE_API_HOST, &url)?;
            ensure!(
                response.status == 200,
                "GET {url}: HTTP {}: {}",
                response.status,
                response.body
            );
            safe_fs::write_atomic(root, &path, serde_json::to_string(&response.body)?.as_bytes())?;
        }
        let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        bodies.push(serde_json::from_str(&text).with_context(|| format!("{} is not JSON", path.display()))?);
    }
    Ok(Answers { bodies })
}

fn answer_path(folder: &Path, request: &CensusRequest) -> PathBuf {
    folder.join(format!("{}.json", request.name))
}

/// All municipalities (`N6[all]`), census year only.
fn request_url(request: &CensusRequest) -> String {
    format!(
        "https://{IBGE_API_HOST}/api/v3/agregados/{}/periodos/2022/variaveis/{}?localidades={}&classificacao={}",
        request.table,
        api::encode_query_value(request.variables),
        api::encode_query_value("N6[all]"),
        api::encode_query_value(request.classifications)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_url_asks_one_table_for_every_municipality() {
        let url = request_url(&RELIGION);
        assert_eq!(
            url,
            "https://servicodados.ibge.gov.br/api/v3/agregados/10198/periodos/2022/variaveis/950\
             ?localidades=N6%5Ball%5D&classificacao=133%5Ball%5D%7C58%5B95253%5D%7C59%5B93024%5D"
        );
    }
}
