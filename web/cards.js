// The three cards of a candidate (step 13d), from candidates/<id>.json (site_data.md §5).
//
// What this file does, function by function:
// 1. showCards: the three cards, in order.
//    1. candidateCard: name, office, party, result, and the votes of each round.
//       - resultBadgeClass: the badge's colour for the result.
//    2. demographyCard: where the votes came from (regions, top municipalities, census relations).
//       - barRow: one row of a bar list (label, bar, value).
//       - relationSentence: one census relation as a sentence about places, never people.
//    3. socialCard: Meta's spend ranges, the TSE's exact boosting, the audience, the accounts.
//       - topRanges: the largest ranges of a `key → [lower, upper]` object.
//       - accountLine: one Instagram account.
// 2. card / definitionRow: the shared pieces.

import {
  OFFICE_LABELS,
  RESULT_LABELS,
  VARIABLE_LABELS,
  audienceLabel,
  labelOf,
} from "./labels.js";
import {
  formatCompact,
  formatNumber,
  formatReaisRange,
  formatShare,
  ownValue,
  textElement,
} from "./page_text.js";

const TOP_SPENDING_ROWS = 5;
const TOP_RELATIONS = 5;
const TOP_MUNICIPALITIES_SHOWN = 5;

// `entry`: the candidate's search.json entry (full name); `themes`: themes.json.
export function showCards(container, { file, entry, themes }) {
  container.replaceChildren(candidateCard(file.card, entry), demographyCard(file.demography), socialCard(file, themes));
}

function candidateCard(cardData, entry) {
  const office = labelOf(OFFICE_LABELS, cardData.office);
  const result = cardData.result === null ? "Sem resultado do TSE" : labelOf(RESULT_LABELS, cardData.result);
  const rounds = cardData.rounds.map((round) =>
    definitionRow(
      `${round.round_number}º turno`,
      `${formatNumber(round.votes)} votos (${formatShare(round.valid_votes_share)})`,
    ),
  );
  if (rounds.length === 0) {
    rounds.push(textElement("p", "Os votos são do titular da chapa.", "card-note"));
  }
  return card(
    cardData.ballot_name,
    textElement("p", entry?.name ?? "", "card-full-name"),
    textElement("p", `${office} · ${cardData.state_abbreviation} · ${cardData.party_abbreviation}`, "card-office"),
    textElement("p", result, resultBadgeClass(cardData.result)),
    ...rounds,
  );
}

// Elected and not elected each have their own colour; the word is always there too (never colour alone).
function resultBadgeClass(result) {
  if (result === "elected") {
    return "badge badge-elected";
  }
  return result === "not_elected" ? "badge badge-not-elected" : "badge";
}

function demographyCard(demography) {
  if (demography === null) {
    return card("De onde vieram os votos", textElement("p", "Sem votos próprios.", "card-note"));
  }
  const regions = Object.entries(demography.votes_by_major_region).sort((first, second) => second[1] - first[1]);
  const totalVotes = regions.reduce((sum, [, votes]) => sum + votes, 0);
  const regionRows = regions.map(([region, votes]) => barRow(region, votes / totalVotes, formatShare(votes / totalVotes)));
  const places = demography.top_municipalities.slice(0, TOP_MUNICIPALITIES_SHOWN).map((place) => {
    const name = place.municipality_name === null ? String(place.ibge_municipality_code) : `${place.municipality_name} (${place.state_abbreviation})`;
    return definitionRow(name, `${formatNumber(place.votes)} (${formatShare(place.share)})`);
  });
  const relations = [...demography.census_relations]
    .sort((first, second) => Math.abs(second.correlation) - Math.abs(first.correlation))
    .slice(0, TOP_RELATIONS)
    .map((relation) => textElement("li", relationSentence(relation)));
  const relationList = document.createElement("ul");
  relationList.className = "relations";
  relationList.append(...relations);
  return card(
    "De onde vieram os votos",
    textElement("h3", "Por região"),
    ...regionRows,
    textElement("h3", "Municípios com mais votos"),
    ...places,
    textElement("h3", "Onde foi melhor"),
    relations.length > 0 ? relationList : textElement("p", "Menos de 30 municípios: sem comparação.", "card-note"),
    textElement("p", "Fala de lugares, não de pessoas: onde a votação foi maior, não quem votou.", "card-note"),
  );
}

function barRow(label, fraction, valueText) {
  const row = document.createElement("div");
  row.className = "bar-row";
  const bar = document.createElement("span");
  bar.className = "bar";
  const fill = document.createElement("span");
  fill.className = "bar-fill";
  fill.style.width = `${Math.max(0, Math.min(1, fraction)) * 100}%`;
  bar.append(fill);
  row.append(textElement("span", label, "bar-label"), bar, textElement("span", valueText, "bar-value"));
  return row;
}

function relationSentence(relation) {
  const direction = relation.correlation >= 0 ? "mais" : "menos";
  const variable = labelOf(VARIABLE_LABELS, relation.variable);
  const strength = formatNumber(relation.correlation);
  return `Votação maior em municípios com ${direction} ${variable} (r = ${strength})`;
}

function socialCard(file, themes) {
  const spending = file.spending;
  const parts = [];
  if (spending !== null) {
    parts.push(
      definitionRow("Anúncios na Meta", spending.meta_reais === null ? "—" : formatReaisRange(spending.meta_reais)),
      definitionRow("Impulsionamento declarado ao TSE", spending.tse_boosting_cents === null ? "—" : `R$ ${formatCompact(spending.tse_boosting_cents / 100)}`),
    );
    const themeRows = topRanges(spending.meta_reais_by_theme).map(([theme, range]) =>
      definitionRow(ownValue(themes.themes, theme)?.label ?? theme, formatReaisRange(range)),
    );
    if (themeRows.length > 0) {
      parts.push(textElement("h3", "Gasto por tema (um anúncio pode ter vários)"), ...themeRows);
    }
    const stateRows = topRanges(spending.meta_reais_by_state).map(([state, range]) => definitionRow(state, formatReaisRange(range)));
    if (stateRows.length > 0) {
      parts.push(textElement("h3", "Gasto por estado"), ...stateRows);
    }
    const audienceRows = topRanges(spending.meta_audience ?? {}).map(([group, [lower, upper]]) =>
      definitionRow(audienceLabel(group), `${formatShare(lower)} a ${formatShare(upper)}`),
    );
    if (audienceRows.length > 0) {
      parts.push(textElement("h3", "Quem viu os anúncios"), ...audienceRows);
    }
  }
  if (file.accounts.length > 0) {
    parts.push(textElement("h3", "Contas no Instagram"), ...file.accounts.map(accountLine));
  }
  if (parts.length === 0) {
    parts.push(textElement("p", "Nenhum anúncio nem conta do Instagram encontrados.", "card-note"));
  }
  return card("Instagram e anúncios", ...parts);
}

function topRanges(rangesByKey) {
  return Object.entries(rangesByKey)
    .sort((first, second) => second[1][1] - first[1][1] || second[1][0] - first[1][0])
    .slice(0, TOP_SPENDING_ROWS);
}

function accountLine(account) {
  let status = `${formatCompact(account.followers_count)} seguidores em ${account.fetched_date.split("-").reverse().join("/")}`;
  if (!account.visible) {
    status = "não encontrada ou não pública";
  }
  if (account.shared) {
    status += " · conta compartilhada com outro candidato";
  }
  return definitionRow(`@${account.username}`, status);
}

function card(title, ...children) {
  const section = document.createElement("section");
  section.className = "card";
  section.append(textElement("h2", title), ...children);
  return section;
}

function definitionRow(label, value) {
  const row = document.createElement("div");
  row.className = "definition-row";
  row.append(textElement("span", label), textElement("span", value, "definition-value"));
  return row;
}
