// Two candidates side by side (UI round 5): the comparison card, each candidate's numbers in their party's
// colour, each row with two bars so the larger number shows at a glance.
//
// What this file does, function by function:
// 1. showComparisonCards: the heading card (both names, whose map and items to show) and three tabs in the
//    strip: the summary rows, where the votes came from, and Instagram and ads, the last two side by side.
//    - paintSides: the two candidates' colours into the page's CSS variables (--first, --second, their
//      text steps and the text on them); unpaintSides puts the defaults back (no comparison).
//    - candidateHeading: one candidate's name, office and party, in their colour (and why, when swapped).
//    - focusButtons: "Mapa e itens de" A or B.
//    - sideBySide: one column per candidate, each with that candidate's parts (cards.js).
//    - comparisonRows: every summary row, from the two candidate files.
//      - roundRows: votes and share of each round either candidate ran in.
//      - followersOf: the followers of a candidate's own visible accounts (shared accounts left out).
//      - mentionsOf: every mention counted per day, added up.
//    - compareRow: one row: label, the two values, the two bars.
//
// Colours: each candidate's party colour (party_colours.js); when the two are too close (the same party, or
// two blue parties) the second gets another, and its heading says so. Each value also sits under its
// candidate's name and next to a swatch, so the colour is never the only clue.

import { SOCIAL_TAB, VOTES_TAB, demographyParts, showTabs, socialParts, tabPanel } from "./cards.js";
import { withExplanation } from "./explanations.js";
import { textColour, textOnColour } from "./party_colours.js";
import { OFFICE_LABELS, RESULT_LABELS, labelOf } from "./labels.js";
import { formatCompact, formatNumber, formatReaisRange, formatShare, textElement } from "./page_text.js";

// What each candidate is called in the page's classes: the first chosen, then the one compared.
export const SIDES = ["first", "second"];

const SUMMARY_TAB = { key: "summary", lines: ["Resumo da", "comparação"] };
const COMPARE_TABS = [SUMMARY_TAB, VOTES_TAB, SOCIAL_TAB];

// `containers`: as in showCards; `files`: the two candidate files; `entries`: their search.json entries;
// `themes`: themes.json; `focus`: 0 or 1, whose map and items are shown; `onFocus(side)`: the focus buttons;
// `startOnSummary`: show the summary tab (a new comparison) instead of the last chosen tab; `colours`: the two
// candidates' colours (distinctPartyColours).
export function showComparisonCards(containers, { files, entries, themes, focus, onFocus, startOnSummary, colours }) {
  paintSides(colours);
  const heading = document.createElement("section");
  heading.className = "card compare-card";
  const headings = document.createElement("div");
  headings.className = "compare-headings";
  headings.append(...files.map((file, side) => candidateHeading(file, entries[side], side, colours[side])));
  heading.append(headings, focusButtons(files, focus, onFocus));
  const panels = {
    summary: tabPanel(...comparisonRows(files)),
    votes: sideBySide(files, (file) => demographyParts(file.demography)),
    social: sideBySide(files, (file) => socialParts(file, themes)),
  };
  containers.cards.replaceChildren(heading, ...Object.values(panels));
  showTabs(containers.tabs, panels, COMPARE_TABS, startOnSummary ? SUMMARY_TAB.key : null);
}

// The page's CSS keeps blue and orange as the defaults (before a comparison is drawn).
function paintSides(colours) {
  const style = document.documentElement.style;
  colours.forEach((colouring, side) => {
    style.setProperty(`--${SIDES[side]}`, colouring.colour);
    style.setProperty(`--${SIDES[side]}-text`, textColour(colouring.colour));
    style.setProperty(`--${SIDES[side]}-on`, textOnColour(colouring.colour));
  });
}

export function unpaintSides() {
  const style = document.documentElement.style;
  for (const side of SIDES) {
    style.removeProperty(`--${side}`);
    style.removeProperty(`--${side}-text`);
    style.removeProperty(`--${side}-on`);
  }
}

// `partsOf(file)`: the elements of one candidate's column.
function sideBySide(files, partsOf) {
  const columns = document.createElement("div");
  columns.className = "compare-columns";
  files.forEach((file, side) => {
    const column = document.createElement("div");
    column.className = `compare-column compare-${SIDES[side]}`;
    column.append(textElement("p", file.card.ballot_name, "compare-column-name"), ...partsOf(file));
    columns.append(column);
  });
  return tabPanel(columns);
}

function candidateHeading(file, entry, side, colouring) {
  const heading = document.createElement("div");
  heading.className = `compare-heading compare-${SIDES[side]}`;
  const swatch = document.createElement("span");
  swatch.className = "compare-swatch";
  const card = file.card;
  heading.append(
    swatch,
    textElement("p", card.ballot_name, "compare-name"),
    textElement("p", entry?.name ?? "", "compare-full-name"),
    textElement("p", `${labelOf(OFFICE_LABELS, card.office)} · ${card.state_abbreviation} · ${card.party_abbreviation}`),
  );
  if (!colouring.own) {
    const reason = colouring.closeTo === card.party_abbreviation ? "mesmo partido" : `cor parecida com a do ${colouring.closeTo}`;
    heading.append(textElement("p", `Em outra cor (${reason})`, "compare-colour-note"));
  }
  return heading;
}

function focusButtons(files, focus, onFocus) {
  const group = document.createElement("div");
  group.className = "compare-focus";
  group.setAttribute("role", "group");
  group.setAttribute("aria-label", "Mapa e itens de");
  group.append(textElement("span", "Mapa e itens de:", "compare-focus-label"));
  files.forEach((file, side) => {
    const button = textElement("button", file.card.ballot_name, `compare-focus-${SIDES[side]}`);
    button.type = "button";
    button.setAttribute("aria-pressed", String(side === focus));
    button.addEventListener("click", () => onFocus(side));
    group.append(button);
  });
  return group;
}

function comparisonRows(files) {
  const [first, second] = files;
  const result = (file) => (file.card.result === null ? "—" : labelOf(RESULT_LABELS, file.card.result));
  const spendUpper = (file) => file.spending?.meta_reais?.[1] ?? 0;
  const boosting = (file) => file.spending?.tse_boosting_cents ?? null;
  const countOf = (file, kind) => file.items.filter((item) => item.kind === kind).length;
  return [
    compareRow({ label: "Resultado", key: "result" }, [result(first), result(second)], null),
    ...roundRows(files),
    compareRow(
      { label: "Gasto em anúncios na Meta", key: "meta_spend" },
      files.map((file) => (file.spending?.meta_reais ? formatReaisRange(file.spending.meta_reais) : "—")),
      [spendUpper(first), spendUpper(second)],
    ),
    compareRow(
      { label: "Impulsionamento declarado ao TSE", key: "tse_boosting" },
      files.map((file) => (boosting(file) === null ? "—" : `R$ ${formatCompact(boosting(file) / 100)}`)),
      [boosting(first) ?? 0, boosting(second) ?? 0],
    ),
    compareRow({ label: "Seguidores no Instagram", key: "followers" }, files.map((file) => formatCompact(followersOf(file))), files.map(followersOf)),
    compareRow({ label: "Posts na linha do tempo", key: "timeline_posts" }, files.map((file) => formatNumber(countOf(file, "post"))), [countOf(first, "post"), countOf(second, "post")]),
    compareRow({ label: "Anúncios próprios", key: "own_ads" }, files.map((file) => formatNumber(countOf(file, "ad"))), [countOf(first, "ad"), countOf(second, "ad")]),
    compareRow({ label: "Menções em anúncios de outros", key: "mentions" }, files.map((file) => formatNumber(mentionsOf(file))), files.map(mentionsOf)),
  ];
}

function roundRows(files) {
  const roundNumbers = [...new Set(files.flatMap((file) => file.card.rounds.map((round) => round.round_number)))].sort();
  return roundNumbers.flatMap((roundNumber) => {
    const rounds = files.map((file) => file.card.rounds.find((round) => round.round_number === roundNumber) ?? null);
    return [
      compareRow(
        { label: `Votos no ${roundNumber}º turno`, key: "round_votes" },
        rounds.map((round) => (round === null ? "—" : formatNumber(round.votes))),
        rounds.map((round) => round?.votes ?? 0),
      ),
      compareRow(
        { label: `Parte dos válidos no ${roundNumber}º turno`, key: "valid_share" },
        rounds.map((round) => (round === null ? "—" : formatShare(round.valid_votes_share))),
        rounds.map((round) => round?.valid_votes_share ?? 0),
      ),
    ];
  });
}

function followersOf(file) {
  return file.accounts
    .filter((account) => account.visible && !account.shared)
    .reduce((sum, account) => sum + (account.followers_count ?? 0), 0);
}

function mentionsOf(file) {
  return Object.values(file.mentions_by_day).reduce((sum, count) => sum + count, 0);
}

// `label` and `key`: the row's label and its "?" (explanations.js); `amounts`: two numbers for the bars (the
// larger fills the row), or null for a row of text only.
function compareRow({ label, key }, texts, amounts) {
  const row = document.createElement("div");
  row.className = "compare-row";
  row.append(withExplanation(textElement("p", label, "compare-label"), key));
  const largest = amounts === null ? 0 : Math.max(...amounts);
  texts.forEach((text, side) => {
    const value = document.createElement("div");
    value.className = `compare-value compare-${SIDES[side]}`;
    value.append(textElement("span", text, "compare-number"));
    if (amounts !== null) {
      const bar = document.createElement("span");
      bar.className = "compare-bar";
      bar.style.width = `${largest > 0 ? (amounts[side] / largest) * 100 : 0}%`;
      value.append(bar);
    }
    row.append(value);
  });
  return row;
}
