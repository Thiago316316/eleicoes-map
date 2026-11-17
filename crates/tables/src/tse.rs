//! Tables built from TSE files by `ingest-tse`, under `data/processed/tse/`.

mod candidatos;
mod municipios;
mod nulls;
mod social;
mod votos;

pub use candidatos::Candidato;
pub use municipios::MunicipioTseIbge;
pub use nulls::{null_code, null_text};
pub use social::{LinkRow, Source, UsernameRow};
pub use votos::VotoMunZona;

use crate::Table;

impl Table for Candidato {
    const NAME: &'static str = "tse/candidatos";
}
impl Table for MunicipioTseIbge {
    const NAME: &'static str = "tse/municipios_tse_ibge";
}
impl Table for VotoMunZona {
    const NAME: &'static str = "tse/votos_munzona";
}
impl Table for LinkRow {
    const NAME: &'static str = "tse/rede_social_candidato";
}
impl Table for UsernameRow {
    const NAME: &'static str = "tse/instagram_usernames";
}
