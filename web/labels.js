// The Portuguese labels of the data's keys (step 13d). Keys are English (site_data.md §1); what a
// visitor reads is Portuguese. A key missing here is shown as it is, never dropped.
//
// What this file does, function by function:
// 1. labelOf: a key's label from one of the tables below, or the key itself.
// 2. audienceLabel: `female_25-34` → "Mulheres, 25 a 34".

import { ownValue } from "./page_text.js";

// The offices of the office filter, in its order, with their rounds.
export const MAP_OFFICES = [
  { office: "president", label: "Presidente", rounds: [1, 2] },
  { office: "governor", label: "Governador", rounds: [1, 2] },
  { office: "senator", label: "Senador", rounds: [1] },
  { office: "federal_deputy", label: "Dep. federal", rounds: [1] },
  { office: "state_deputy", label: "Dep. estadual", rounds: [1] },
  { office: "district_deputy", label: "Dep. distrital", rounds: [1] },
];

export const OFFICE_LABELS = {
  president: "Presidente",
  vice_president: "Vice-presidente",
  governor: "Governador(a)",
  vice_governor: "Vice-governador(a)",
  senator: "Senador(a)",
  federal_deputy: "Deputado(a) federal",
  state_deputy: "Deputado(a) estadual",
  district_deputy: "Deputado(a) distrital",
  first_senate_substitute: "1º suplente de senador",
  second_senate_substitute: "2º suplente de senador",
  other: "Outro cargo",
};

export const RESULT_LABELS = { elected: "Eleito(a)", not_elected: "Não eleito(a)" };

export const FORMAT_LABELS = { reel: "Reel", image: "Imagem", carousel: "Carrossel", video: "Vídeo" };

export const RANKING_LABELS = {
  most_paid: "Anúncios mais caros até o dia",
  spending: "Anúncios no ar no dia",
  most_viewed: "Posts mais vistos",
  most_engaged: "Posts com mais curtidas e comentários",
};

// What the correlation compares with: "municípios com mais <label>".
export const VARIABLE_LABELS = {
  catholic_share: "católicos",
  evangelical_share: "evangélicos",
  spiritist_share: "espíritas",
  umbanda_candomble_share: "umbanda e candomblé",
  other_religions_share: "outras religiões",
  no_religion_share: "pessoas sem religião",
  urban_share: "população urbana",
  literacy_rate: "alfabetização",
  income_per_person_mean: "renda média por pessoa",
  income_per_person_median: "renda mediana por pessoa",
  voters_aged_16_17_share: "eleitores de 16 e 17 anos",
  voters_aged_18_24_share: "eleitores de 18 a 24 anos",
  voters_aged_25_34_share: "eleitores de 25 a 34 anos",
  voters_aged_35_44_share: "eleitores de 35 a 44 anos",
  voters_aged_45_59_share: "eleitores de 45 a 59 anos",
  voters_aged_60_or_more_share: "eleitores de 60 anos ou mais",
  women_share: "eleitoras mulheres",
  schooling_illiterate_share: "eleitores analfabetos",
  schooling_reads_and_writes_share: "eleitores que só leem e escrevem",
  schooling_elementary_incomplete_share: "eleitores com fundamental incompleto",
  schooling_elementary_complete_share: "eleitores com fundamental completo",
  schooling_high_school_incomplete_share: "eleitores com médio incompleto",
  schooling_high_school_complete_share: "eleitores com médio completo",
  schooling_college_incomplete_share: "eleitores com superior incompleto",
  schooling_college_complete_share: "eleitores com superior completo",
};

export const PLATFORM_LABELS = {
  facebook: "Facebook",
  instagram: "Instagram",
  messenger: "Messenger",
  audience_network: "Audience Network",
  threads: "Threads",
};

export function labelOf(table, key) {
  const label = ownValue(table, key);
  return typeof label === "string" ? label : String(key);
}

const GENDER_LABELS = { female: "Mulheres", male: "Homens", unknown: "Não informado" };

export function audienceLabel(key) {
  const [gender, ageBand] = key.split("_");
  const ageText = ageBand === undefined ? "" : `, ${ageBand.replace("-", " a ")}`;
  return `${labelOf(GENDER_LABELS, gender)}${ageText}`;
}
