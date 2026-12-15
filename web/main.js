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
// 3. showCandidate: reads candidates/<id>.json, then fills the cards, the map and the timeline.
//    - candidateIdFromLink: the id in the address, if it is one.
// 4. showError: a message instead of wrong numbers.

import { showCards } from "./cards.js";
import { MAP_OFFICES } from "./labels.js";
import { createMap, resizeMap, showCandidateMap, showOfficeMap } from "./map.js";
import { makeResizer } from "./resizers.js";
import { checkVersion, fetchSiteFile, fetchSiteText, formatDay, textElement } from "./page_text.js";
import { createSearchBox } from "./search.js";
import { hideTimeline, showTimeline } from "./timeline.js";

const page = {
  settings: null,
  settingsText: null,
  themes: null,
  candidatesById: new Map(),
  office: MAP_OFFICES[0],
  roundNumber: 2,
  candidate: null,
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
  page.candidatesById = new Map(search.candidates.map((candidate) => [candidate.candidate_id, candidate]));
  const mapLoaded = createMap({ container: "map", legend: byId("map-legend"), details: byId("map-details") });
  buildOfficeFilter();
  createSearchBox({
    input: byId("search-input"),
    list: byId("search-results"),
    candidates: search.candidates,
    onChoose: (candidate) => showCandidate(candidate.candidate_id),
  });
  byId("clear-candidate").addEventListener("click", () => showOffice());
  makeResizers();
  await mapLoaded;
  const linked = candidateIdFromLink();
  await (linked !== null && page.candidatesById.has(linked) ? showCandidate(linked) : showOffice());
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
      return page.candidate === null ? showOffice() : showCandidateMap(page.candidate, String(roundNumber));
    });
    return button;
  });
  byId("round-filter").replaceChildren(...rounds);
}

async function showOffice() {
  page.candidate = null;
  history.replaceState(null, "", location.pathname);
  hideTimeline(timelineElements);
  byId("cards").replaceChildren(textElement("p", "Busque um candidato para ver seus votos, gastos e posts.", "card-note"));
  byId("clear-candidate").hidden = true;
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
    const fileText = await fetchSiteText(`candidates/${candidateId}.json`);
    const file = JSON.parse(fileText);
    checkVersion(file, "arquivo do candidato");
    page.candidate = file;
    history.replaceState(null, "", `#candidato=${candidateId}`);
    const containers = { cards: byId("cards"), tabs: byId("card-tabs") };
    showCards(containers, { file, entry: page.candidatesById.get(candidateId), themes: page.themes });
    byId("clear-candidate").hidden = false;
    const rounds = Object.keys(file.votes_by_municipality).map(Number);
    page.roundNumber = rounds.length > 0 ? Math.max(...rounds) : 1;
    markChosen(file.card.office, page.roundNumber, rounds);
    showCandidateMap(file, String(page.roundNumber));
    await showTimeline(timelineElements, { file, fileText, ...page });
  } catch (error) {
    showError(error);
  }
  resizeMap();
}

function candidateIdFromLink() {
  const match = /^#candidato=(\d{1,15})$/u.exec(location.hash);
  return match === null ? null : Number(match[1]);
}

function showError(error) {
  console.error(error);
  byId("cards").replaceChildren(textElement("p", `Erro: ${error.message}`, "card-note error"));
}

start().catch(showError);
