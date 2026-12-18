// The three cards of a candidate (step 13d), from candidates/<id>.json (site_data.md §5). The candidate card is
// always shown; the other two share one place, switched by tabs on the column's outer edge (UI round 4).
// The comparison (compare.js) uses the same tabs and the same parts, one column per candidate.
//
// What this file does, function by function:
// 1. showCards: the candidate card and the chosen tab's card in the column; the tabs on its outer edge.
//    1. candidateCard: name, office, party, result, and the votes of each round.
//       - officeLine: office, state and party, with the party's colour (party_colours.js) before its name.
//       - badgeLine / resultBadgeClass: the badge (with its "?"), and its colour for the result.
//    2. showTabs: the tab buttons, stacked, in the strip; shows the chosen (or preferred) tab's panel.
//       - cardTabs: the buttons; a click (or the arrow keys) shows that tab's panel, hides the others.
//       - chooseTab: marks the chosen tab and shows its panel.
//    3. demographyParts: where the votes came from (regions, top municipalities, census relations).
//       - barRow: one row of a bar list (label, bar, value).
//       - relationSentence: one census relation as a sentence about places, never people.
//    4. socialParts: Meta's spend ranges, the TSE's exact boosting, the audience, the accounts.
//       - topRanges: the largest ranges of a `key → [lower, upper]` object.
//       - accountLine: one Instagram account.
// 2. card / tabPanel / definitionRow / heading: the shared pieces (a label's "?" from explanations.js).

import { withExplanation } from "./explanations.js";
import { partyColour } from "./party_colours.js";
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

// The tabs, in order, each label on two lines. The chosen one is kept when another candidate is picked.
export const VOTES_TAB = { key: "votes", lines: ["De onde vieram", "os votos"] };
export const SOCIAL_TAB = { key: "social", lines: ["Instagram e", "anúncios"] };
const CARD_TABS = [VOTES_TAB, SOCIAL_TAB];
let chosenTab = VOTES_TAB.key;
// The tabs shown now (one candidate, or the comparison's).
let shownTabs = CARD_TABS;

// `entry`: the candidate's search.json entry (full name); `themes`: themes.json.
// `containers.cards`: the card column; `containers.tabs`: the tabs' place in the strip on its outer edge.
export function showCards(containers, { file, entry, themes }) {
  const panels = {
    votes: tabPanel(...demographyParts(file.demography)),
    social: tabPanel(...socialParts(file, themes)),
  };
  containers.cards.replaceChildren(candidateCard(file.card, entry), ...Object.values(panels));
  showTabs(containers.tabs, panels, CARD_TABS, null);
}

// `panels`: key → panel, already in the column; `tabs`: their buttons, in order; `preferred`: a key to show
// instead of the last chosen one (null keeps the last chosen, if this set has it).
export function showTabs(tabSlot, panels, tabs, preferred) {
  shownTabs = tabs;
  tabSlot.replaceChildren(cardTabs(panels));
  const wanted = preferred ?? chosenTab;
  chooseTab(tabs.some((tab) => tab.key === wanted) ? wanted : tabs[0].key);
}

function cardTabs(panels) {
  const tabList = document.createElement("div");
  tabList.className = "card-tab-list";
  tabList.setAttribute("role", "tablist");
  tabList.setAttribute("aria-orientation", "vertical");
  tabList.setAttribute("aria-label", "Informações do candidato");
  for (const { key, lines } of shownTabs) {
    const tab = document.createElement("button");
    tab.className = "card-tab";
    tab.append(...lines.map((line) => textElement("span", line, "card-tab-line")));
    tab.type = "button";
    tab.id = `card-tab-${key}`;
    tab.dataset.tab = key;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-controls", `card-panel-${key}`);
    tab.addEventListener("click", () => chooseTab(key));
    tabList.append(tab);
    panels[key].id = `card-panel-${key}`;
    panels[key].setAttribute("role", "tabpanel");
    panels[key].setAttribute("aria-labelledby", tab.id);
  }
  tabList.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (step !== undefined) {
      event.preventDefault();
      const position = shownTabs.findIndex((tab) => tab.key === chosenTab);
      const next = shownTabs[(position + step + shownTabs.length) % shownTabs.length].key;
      chooseTab(next);
      document.getElementById(`card-tab-${next}`).focus();
    }
  });
  return tabList;
}

function chooseTab(key) {
  chosenTab = key;
  for (const { key: tabKey } of shownTabs) {
    const chosen = tabKey === key;
    const tab = document.getElementById(`card-tab-${tabKey}`);
    tab.setAttribute("aria-selected", String(chosen));
    tab.tabIndex = chosen ? 0 : -1;
    document.getElementById(`card-panel-${tabKey}`).hidden = !chosen;
  }
}

function candidateCard(cardData, entry) {
  const office = labelOf(OFFICE_LABELS, cardData.office);
  const result = cardData.result === null ? "Sem resultado do TSE" : labelOf(RESULT_LABELS, cardData.result);
  const rounds = cardData.rounds.map((round) =>
    definitionRow(
      `${round.round_number}º turno`,
      `${formatNumber(round.votes)} votos (${formatShare(round.valid_votes_share)})`,
      "round_votes",
    ),
  );
  if (rounds.length === 0) {
    rounds.push(textElement("p", "Os votos são do titular da chapa.", "card-note"));
  }
  return card(
    cardData.ballot_name,
    textElement("p", entry?.name ?? "", "card-full-name"),
    officeLine(office, cardData),
    withExplanation(badgeLine(textElement("span", result, resultBadgeClass(cardData.result))), "result"),
    ...rounds,
  );
}

function officeLine(office, cardData) {
  const line = textElement("p", `${office} · ${cardData.state_abbreviation} · `, "card-office");
  const swatch = document.createElement("span");
  swatch.className = "swatch party-swatch";
  swatch.style.background = partyColour(cardData.party_abbreviation);
  line.append(swatch, textElement("span", cardData.party_abbreviation));
  return line;
}

function badgeLine(badge) {
  const line = document.createElement("div");
  line.className = "badge-line";
  line.append(badge);
  return line;
}

// Elected and not elected each have their own colour; the word is always there too (never colour alone).
function resultBadgeClass(result) {
  if (result === "elected") {
    return "badge badge-elected";
  }
  return result === "not_elected" ? "badge badge-not-elected" : "badge";
}

export function demographyParts(demography) {
  if (demography === null) {
    return [textElement("p", "Sem votos próprios.", "card-note")];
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
  return [
    heading("Por região", "by_region"),
    ...regionRows,
    heading("Municípios com mais votos", "top_municipalities"),
    ...places,
    heading("Onde foi melhor", "census_relations"),
    relations.length > 0 ? relationList : textElement("p", "Menos de 30 municípios: sem comparação.", "card-note"),
    textElement("p", "Fala de lugares, não de pessoas: onde a votação foi maior, não quem votou.", "card-note"),
  ];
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

export function socialParts(file, themes) {
  const spending = file.spending;
  const parts = [];
  if (spending !== null) {
    parts.push(
      definitionRow("Anúncios na Meta", spending.meta_reais === null ? "—" : formatReaisRange(spending.meta_reais), "meta_spend"),
      definitionRow("Impulsionamento declarado ao TSE", spending.tse_boosting_cents === null ? "—" : `R$ ${formatCompact(spending.tse_boosting_cents / 100)}`, "tse_boosting"),
    );
    const themeRows = topRanges(spending.meta_reais_by_theme).map(([theme, range]) =>
      definitionRow(ownValue(themes.themes, theme)?.label ?? theme, formatReaisRange(range)),
    );
    if (themeRows.length > 0) {
      parts.push(heading("Gasto por tema (um anúncio pode ter vários)", "spend_by_theme"), ...themeRows);
    }
    const stateRows = topRanges(spending.meta_reais_by_state).map(([state, range]) => definitionRow(state, formatReaisRange(range)));
    if (stateRows.length > 0) {
      parts.push(heading("Gasto por estado", "spend_by_state"), ...stateRows);
    }
    const audienceRows = topRanges(spending.meta_audience ?? {}).map(([group, [lower, upper]]) =>
      definitionRow(audienceLabel(group), `${formatShare(lower)} a ${formatShare(upper)}`),
    );
    if (audienceRows.length > 0) {
      parts.push(heading("Quem viu os anúncios", "audience"), ...audienceRows);
    }
  }
  if (file.accounts.length > 0) {
    parts.push(heading("Contas no Instagram", "accounts"), ...file.accounts.map(accountLine));
  }
  if (parts.length === 0) {
    parts.push(textElement("p", "Nenhum anúncio nem conta do Instagram encontrados.", "card-note"));
  }
  return parts;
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

// A tab's card: its title is the tab's label, so the panel has none of its own.
export function tabPanel(...children) {
  const section = document.createElement("section");
  section.className = "card card-panel";
  section.append(...children);
  return section;
}

function card(title, ...children) {
  const section = document.createElement("section");
  section.className = "card";
  section.append(textElement("h2", title), ...children);
  return section;
}

// `explanationKey`: the label's "?" (explanations.js), or none.
function definitionRow(label, value, explanationKey = null) {
  const row = document.createElement("div");
  row.className = "definition-row";
  const labelElement = textElement("span", label, "definition-label");
  if (explanationKey !== null) {
    withExplanation(labelElement, explanationKey);
  }
  row.append(labelElement, textElement("span", value, "definition-value"));
  return row;
}

// A section's title, with its "?" (explanations.js).
function heading(title, explanationKey) {
  return withExplanation(textElement("h3", title), explanationKey);
}
