// The page (step 13d): office filter, search box, map, cards and timeline. Each part is its own file;
// this one loads the site files and passes the choices between them.
//
// What this file does, function by function:
// 1. start: reads settings.json, search.json and themes.json, starts the map, wires the controls, then shows
//    the candidate of the link (#candidato=<id>) or the office map.
//    - showDataDates: "data up to..." in the footer (settings.json `data_dates`).
//    - buildOfficeFilter: the office buttons and the round buttons.
//    - makeResizers: the drag handles of the timeline and of the card column (resizers.js).
// 2. showOffice: the office map of the filter (no candidate chosen).
//    - markChosen: which button of a group is pressed.
// 3. showCandidate: reads candidates/<id>.json (and leaves any comparison), then shows it.
//    - readCandidate: one candidate file, as text and parsed.
//    - showChosenCandidate: fills the cards, the map and the timeline for the candidate.
//    - showFocusedMap: the map of the candidate in focus, in their colour.
//    - candidateColours: the colours of the candidate (and the one compared): their parties' (party_colours.js).
//    - linkedCandidates: the ids in the address (#candidato=<id>, and &comparar=<id>), if they are ids.
// 4. Comparison (compare.js): chooseComparison turns the search box into "compare with" (or back);
//    startComparison reads the second candidate; showComparison draws the comparison cards and tabs, both
//    candidates' sums and the map and items of the one in focus; leaveComparison goes back.
// 5. openSources: the "Fontes e links" window (sources.js) for what is on screen.
//    openGraphView: the "Ver gráficos" window (charts.js) for the candidate in focus.
// 6. showError: a message instead of wrong numbers.

import { showCards } from "./cards.js";
import { openCharts } from "./charts.js";
import { showComparisonCards, unpaintSides } from "./compare.js";
import { explanationButton } from "./explanations.js";
import { MAP_OFFICES } from "./labels.js";
import { createMap, resizeMap, showCandidateMap, showOfficeMap } from "./map.js";
import { distinctPartyColours } from "./party_colours.js";
import { makeResizer } from "./resizers.js";
import { checkVersion, fetchSiteFile, fetchSiteText, formatDay, textElement } from "./page_text.js";
import { createSearchBox } from "./search.js";
import { openSourcesPanel } from "./sources.js";
import { hideTimeline, showTimeline } from "./timeline.js";

const page = {
  settings: null,
  settingsText: null,
  themes: null,
  candidatesById: new Map(),
  // search.json's entries, in its order (the "every candidate" download).
  candidateList: [],
  office: MAP_OFFICES[0],
  roundNumber: 2,
  candidate: null,
  candidateText: null,
  candidateId: null,
  // The candidate compared: { id, file, fileText }, or null; `focus`: 0 or 1, whose map and items are shown.
  compared: null,
  focus: 0,
  // The search box picks the candidate to compare with (after "Comparar com outro candidato").
  choosingComparison: false,
};

const byId = (id) => document.getElementById(id);
const timelineElements = {
  container: byId("timeline-area"),
  slider: byId("timeline-day"),
  dayLabel: byId("timeline-day-label"),
  ranking: byId("timeline-ranking"),
  theme: byId("timeline-theme"),
  format: byId("timeline-format"),
  track: byId("timeline-track"),
  sums: byId("timeline-sums"),
  ranked: byId("timeline-ranked"),
  more: byId("timeline-more"),
};

async function start() {
  page.settingsText = await fetchSiteText("settings.json");
  page.settings = JSON.parse(page.settingsText);
  checkVersion(page.settings, "settings.json");
  showDataDates(page.settings.data_dates);
  const [search, themes] = await Promise.all([fetchSiteFile("search.json"), fetchSiteFile("themes.json")]);
  page.themes = themes;
  page.candidateList = search.candidates;
  page.candidatesById = new Map(search.candidates.map((candidate) => [candidate.candidate_id, candidate]));
  byId("sources-open").addEventListener("click", openSources);
  const mapLoaded = createMap({ container: "map", legend: byId("map-legend"), details: byId("map-details") });
  buildOfficeFilter();
  createSearchBox({
    input: byId("search-input"),
    list: byId("search-results"),
    candidates: search.candidates,
    onChoose: (candidate) =>
      page.choosingComparison ? startComparison(candidate.candidate_id) : showCandidate(candidate.candidate_id),
  });
  byId("clear-candidate").addEventListener("click", () => showOffice());
  byId("charts-open").addEventListener("click", openGraphView);
  byId("compare-start").addEventListener("click", () => chooseComparison(!page.choosingComparison));
  byId("compare-exit").addEventListener("click", () => leaveComparison());
  byId("search-input").addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      chooseComparison(false);
    }
  });
  byId("timeline-ranking").after(explanationButton("rankings"));
  makeResizers();
  await mapLoaded;
  const [linked, linkedCompared] = linkedCandidates();
  if (linked === null || !page.candidatesById.has(linked)) {
    await showOffice();
    return;
  }
  await showCandidate(linked);
  if (linkedCompared !== null && page.candidatesById.has(linkedCompared)) {
    await startComparison(linkedCompared);
  }
}

// The timeline (drag its top edge) and the card column (drag its right edge) can be resized; sizes in pixels.
function makeResizers() {
  makeResizer({
    handle: byId("timeline-resizer"),
    target: byId("timeline-area"),
    property: "height",
    direction: -1,
    defaultSize: () => window.innerHeight * 0.4,
    minimum: () => 120,
    maximum: () => window.innerHeight - 160,
    storageKey: "eleicoes.timelineHeight",
  });
  makeResizer({
    handle: byId("side-resizer"),
    target: byId("side"),
    property: "width",
    direction: 1,
    defaultSize: () => Math.min(560, Math.max(380, window.innerWidth * 0.3)),
    minimum: () => 280,
    maximum: () => window.innerWidth * 0.65,
    storageKey: "eleicoes.sideWidth",
  });
}

function showDataDates(dataDates) {
  const parts = [
    ["votos do TSE", dataDates.tse],
    ["anúncios da Meta", dataDates.meta_ads],
    ["Instagram", dataDates.instagram],
  ].filter(([, day]) => day !== null);
  const text = parts.map(([source, day]) => `${source} até ${formatDay(day)}`).join(" · ");
  byId("data-dates").textContent = `Dados: ${text}.`;
}

function buildOfficeFilter() {
  const buttons = MAP_OFFICES.map((entry) => {
    const button = textElement("button", entry.label);
    button.type = "button";
    button.dataset.office = entry.office;
    button.addEventListener("click", () => {
      page.office = entry;
      page.roundNumber = Math.max(...entry.rounds);
      showOffice();
    });
    return button;
  });
  byId("office-filter").replaceChildren(...buttons);
  const rounds = [1, 2].map((roundNumber) => {
    const button = textElement("button", `${roundNumber}º turno`);
    button.type = "button";
    button.dataset.round = String(roundNumber);
    button.addEventListener("click", () => {
      page.roundNumber = roundNumber;
      return page.candidate === null ? showOffice() : showFocusedMap();
    });
    return button;
  });
  byId("round-filter").replaceChildren(...rounds);
}

async function showOffice() {
  page.candidate = null;
  page.compared = null;
  history.replaceState(null, "", location.pathname);
  hideTimeline(timelineElements);
  chooseComparison(false);
  byId("cards").replaceChildren(textElement("p", "Busque um candidato para ver seus votos, gastos e posts.", "card-note"));
  byId("card-tabs").hidden = true;
  markChosen(page.office.office, page.roundNumber, page.office.rounds);
  try {
    const mapFile = await fetchSiteFile(`maps/${page.office.office}_round_${page.roundNumber}.json`);
    showOfficeMap(mapFile, page.office.label, page.candidatesById);
  } catch (error) {
    showError(error);
  }
  resizeMap();
}

function markChosen(office, roundNumber, rounds) {
  for (const button of byId("office-filter").children) {
    button.setAttribute("aria-pressed", String(button.dataset.office === office));
  }
  for (const button of byId("round-filter").children) {
    button.setAttribute("aria-pressed", String(Number(button.dataset.round) === roundNumber));
    button.hidden = !rounds.includes(Number(button.dataset.round));
  }
}

async function showCandidate(candidateId) {
  try {
    const { file, fileText } = await readCandidate(candidateId);
    Object.assign(page, { candidate: file, candidateText: fileText, candidateId, compared: null, focus: 0 });
    history.replaceState(null, "", `#candidato=${candidateId}`);
    await showChosenCandidate();
  } catch (error) {
    showError(error);
  }
  resizeMap();
}

async function readCandidate(candidateId) {
  const fileText = await fetchSiteText(`candidates/${candidateId}.json`);
  const file = JSON.parse(fileText);
  checkVersion(file, "arquivo do candidato");
  return { file, fileText };
}

async function showChosenCandidate() {
  const file = page.candidate;
  const containers = { cards: byId("cards"), tabs: byId("card-tab-slot") };
  showCards(containers, { file, entry: page.candidatesById.get(page.candidateId), themes: page.themes });
  byId("card-tabs").hidden = false;
  byId("compare-exit").hidden = true;
  unpaintSides();
  const rounds = Object.keys(file.votes_by_municipality).map(Number);
  page.roundNumber = rounds.length > 0 ? Math.max(...rounds) : 1;
  markChosen(file.card.office, page.roundNumber, rounds);
  showFocusedMap();
  await showTimeline(timelineElements, { file, fileText: page.candidateText, ...page, compared: null });
}

function showFocusedMap() {
  const file = page.focus === 1 && page.compared !== null ? page.compared.file : page.candidate;
  const rounds = Object.keys(file.votes_by_municipality).map(Number);
  const roundNumber = rounds.includes(page.roundNumber) || rounds.length === 0 ? page.roundNumber : Math.max(...rounds);
  markChosen(file.card.office, roundNumber, rounds);
  const focus = page.compared === null ? 0 : page.focus;
  showCandidateMap(file, String(roundNumber), candidateColours()[focus].colour);
}

function candidateColours() {
  const files = page.compared === null ? [page.candidate] : [page.candidate, page.compared.file];
  return distinctPartyColours(files.map((file) => file.card.party_abbreviation));
}

// `choosing`: true turns the search box into "compare with" (orange), false back to the normal search.
function chooseComparison(choosing) {
  page.choosingComparison = choosing && page.candidate !== null;
  byId("search").classList.toggle("choosing-comparison", page.choosingComparison);
  byId("search-label").textContent = page.choosingComparison ? "Comparar com qual candidato?" : "Buscar candidato";
  byId("compare-start").setAttribute("aria-pressed", String(page.choosingComparison));
  if (page.choosingComparison) {
    byId("search-input").focus();
  }
}

async function startComparison(candidateId) {
  chooseComparison(false);
  if (candidateId === page.candidateId) {
    return;
  }
  try {
    const { file, fileText } = await readCandidate(candidateId);
    page.compared = { id: candidateId, file, fileText };
    page.focus = 0;
    history.replaceState(null, "", `#candidato=${page.candidateId}&comparar=${candidateId}`);
    await showComparison(true);
  } catch (error) {
    showError(error);
  }
  resizeMap();
}

// `startOnSummary`: a new comparison opens on the summary tab; a change of focus keeps the tab.
async function showComparison(startOnSummary) {
  const files = [page.candidate, page.compared.file];
  const entries = [page.candidatesById.get(page.candidateId), page.candidatesById.get(page.compared.id)];
  const onFocus = (side) => {
    page.focus = side;
    showComparison(false);
  };
  const containers = { cards: byId("cards"), tabs: byId("card-tab-slot") };
  const colours = candidateColours();
  showComparisonCards(containers, { files, entries, themes: page.themes, focus: page.focus, onFocus, startOnSummary, colours });
  byId("card-tabs").hidden = false;
  byId("compare-exit").hidden = false;
  showFocusedMap();
  const timelineOptions = { file: page.candidate, fileText: page.candidateText, ...page };
  await showTimeline(timelineElements, { ...timelineOptions, compared: page.compared, focus: page.focus });
}

async function leaveComparison() {
  chooseComparison(false);
  page.compared = null;
  page.focus = 0;
  history.replaceState(null, "", `#candidato=${page.candidateId}`);
  await showChosenCandidate();
  resizeMap();
}

function linkedCandidates() {
  const match = /^#candidato=(\d{1,15})(?:&comparar=(\d{1,15}))?$/u.exec(location.hash);
  if (match === null) {
    return [null, null];
  }
  return [Number(match[1]), match[2] === undefined ? null : Number(match[2])];
}

// "Fontes e links", for what is on screen: the office map, and the candidate (and the one compared).
function openSources() {
  const candidates = [page.candidate, page.compared?.file].filter((file) => file !== null && file !== undefined);
  // The map of the candidate's office when it has one (vices and substitutes don't), else the filter's.
  const office = MAP_OFFICES.find((entry) => entry.office === page.candidate?.card.office) ?? page.office;
  const roundNumber = office.rounds.includes(page.roundNumber) ? page.roundNumber : office.rounds.at(-1);
  const state = { ...page, office, roundNumber, candidates, dataDates: page.settings.data_dates };
  openSourcesPanel(byId("sources-dialog"), state);
}

function openGraphView() {
  const files = page.compared === null ? [page.candidate] : [page.candidate, page.compared.file];
  const focus = page.compared === null ? 0 : page.focus;
  openCharts(byId("charts-dialog"), { files, themes: page.themes, focus, colours: candidateColours().map((entry) => entry.colour) });
}

function showError(error) {
  console.error(error);
  byId("cards").replaceChildren(textElement("p", `Erro: ${error.message}`, "card-note error"));
}

start().catch(showError);
