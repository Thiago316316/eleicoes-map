// The map in the center (step 13d): with no candidate, who was most voted in each municipality for
// the office of the filter; with a candidate, their share of the valid votes in each municipality.
//
// The shapes come from tiles/municipalities_2025.pmtiles (ingest-ibge); the votes from maps/*.json and
// candidates/*.json (site_data.md §4, §5), joined here on `ibge_municipality_code` (`promoteId`).
//
// What this file does, function by function:
// 1. createMap: the map, its two fill layers and the hover box; resolves once loaded. Fits again whenever
//    its box changes size (resizeMap).
//    - mapStyle: the sources and layers.
//    - watchHover: the hover outline and the details box.
// 2. showOfficeMap: colours each municipality by the party of its most voted candidate.
//    - partySlots: the 3 parties with most municipalities get their own colour (party_colours.js, swapped
//      when too close to another); the others are grey.
//    - showOfficeLegend / officeDetails: the legend (with a note on a swapped colour), and the details of
//      one municipality.
//      - legendRow: one party's row.
// 3. showCandidateMap: colours each municipality by the candidate's share there, in the candidate's colour
//    (their party's, or the one swapped in for a comparison).
//    - shareScale: the share at the dark end (the 95th percentile, so one town doesn't wash out the rest).
//    - showCandidateLegend / candidateDetails: the legend, and the details of one municipality.
// 4. clearVotes: removes the previous view's colours.
// 5. resizeMap: fits the map to its box again, on Brazil or on the candidate's state.
//    - stateBounds: the box around a state's municipalities, from the loaded tiles.
//      - extendBounds: grows a box by every point of a geometry.
//
// Colours (the dataviz rules): a choropleth keeps at most 3 categorical hues, so the office view colours the 3
// parties with most municipalities, each in its own colour, and folds the rest into "Outros"; the legend
// names each party (never colour alone). The candidate view is one hue, dark (little) to light (much). Rule #12: texts only with textContent.

import { withExplanation } from "./explanations.js";
import { distinctPartyColours, shareRamp } from "./party_colours.js";
import * as maplibregl from "./vendor/maplibre-gl.mjs";
import { formatNumber, formatShare, ownValue, textElement } from "./page_text.js";

const TILES_URL = new URL("tiles/municipalities_2025.pmtiles", document.baseURI).href;
const LAYER = "municipalities"; // the tippecanoe layer name (ingest-ibge/src/tiles.rs)
const SOURCE = { source: "municipalities", sourceLayer: LAYER };
const PARTIES_COLOURED = 3;
const OTHER_PARTIES_COLOUR = "#6e7076";
const NO_DATA_COLOUR = "#2c2e33";
const MAP_BACKGROUND = "#17181b";
const DEPUTY_NAMES_SHOWN = 5;
const BRAZIL_BOUNDS = [
  [-74, -34],
  [-34.7, 5.3],
];
// Room for the legend, at the top left.
const FIT_PADDING = { top: 20, bottom: 20, left: 270, right: 20 };

let map = null;
let currentView = null;
let legendElement = null;
let detailsElement = null;
let fittedState = "BR";

export function createMap({ container, legend, details }) {
  legendElement = legend;
  detailsElement = details;
  const protocol = new pmtiles.Protocol();
  maplibregl.addProtocol("pmtiles", protocol.tile);
  map = new maplibregl.Map({
    container,
    center: [-53, -15],
    zoom: 3.4,
    minZoom: 2,
    // Wide enough for a short, wide map box (the timeline open) to show all of Brazil.
    maxBounds: [
      [-140, -60],
      [20, 30],
    ],
    attributionControl: { customAttribution: "Votos: TSE · Malha municipal: IBGE" },
    style: mapStyle(),
  });
  map.addControl(new maplibregl.NavigationControl({ showCompass: false }));
  return new Promise((resolve) => {
    map.on("load", () => {
      watchHover();
      // The map's box changes when the timeline opens, closes or fills: fit again each time.
      new ResizeObserver(() => resizeMap()).observe(document.getElementById(container));
      resolve();
    });
  });
}

function mapStyle() {
  const fillLayer = (id, visibility) => ({
    id,
    type: "fill",
    source: "municipalities",
    "source-layer": LAYER,
    layout: { visibility },
    paint: { "fill-color": NO_DATA_COLOUR },
  });
  return {
    version: 8,
    sources: {
      municipalities: {
        type: "vector",
        url: `pmtiles://${TILES_URL}`,
        promoteId: { [LAYER]: "ibge_municipality_code" },
      },
    },
    layers: [
      { id: "background", type: "background", paint: { "background-color": MAP_BACKGROUND } },
      fillLayer("office-fill", "visible"),
      fillLayer("candidate-fill", "none"),
      {
        id: "municipalities-border",
        type: "line",
        source: "municipalities",
        "source-layer": LAYER,
        paint: {
          "line-color": MAP_BACKGROUND,
          "line-width": ["interpolate", ["linear"], ["zoom"], 4, 0, 6, 0.3, 10, 1],
        },
      },
      {
        id: "municipalities-hover",
        type: "line",
        source: "municipalities",
        "source-layer": LAYER,
        paint: {
          "line-color": "#f2f2ee",
          "line-width": ["case", ["boolean", ["feature-state", "hover"], false], 2, 0],
        },
      },
    ],
  };
}

function watchHover() {
  let hoveredCode = null;
  const setHover = (code, hover) => {
    if (code !== null) {
      map.setFeatureState({ ...SOURCE, id: code }, { hover });
    }
  };
  const showDetails = (event) => {
    const feature = event.features[0];
    if (feature.id !== hoveredCode) {
      setHover(hoveredCode, false);
      hoveredCode = feature.id;
      setHover(hoveredCode, true);
      detailsElement.replaceChildren(...(currentView?.details(feature.properties) ?? []));
      detailsElement.hidden = false;
    }
    map.getCanvas().style.cursor = "pointer";
  };
  for (const layer of ["office-fill", "candidate-fill"]) {
    map.on("mousemove", layer, showDetails);
    map.on("mouseleave", layer, () => {
      setHover(hoveredCode, false);
      hoveredCode = null;
      detailsElement.hidden = true;
      map.getCanvas().style.cursor = "";
    });
  }
}

// `mapFile`: maps/<office>_round_<n>.json; `candidatesById`: search.json's entries by id.
export function showOfficeMap(mapFile, officeLabel, candidatesById) {
  clearVotes();
  const partyOf = (candidateId) => candidatesById.get(candidateId)?.party_abbreviation ?? "?";
  const slots = partySlots(mapFile, partyOf);
  for (const [code, municipality] of Object.entries(mapFile.municipalities)) {
    const slot = slots.colourSlot.get(partyOf(municipality.most_voted)) ?? -1;
    map.setFeatureState({ ...SOURCE, id: Number(code) }, { has_result: true, slot });
  }
  const colours = slots.colours.flatMap((entry, slot) => [slot, entry.colour]);
  map.setPaintProperty("office-fill", "fill-color", [
    "case",
    ["boolean", ["feature-state", "has_result"], false],
    ["match", ["to-number", ["feature-state", "slot"], -1], ...colours, OTHER_PARTIES_COLOUR],
    NO_DATA_COLOUR,
  ]);
  showLayer("office-fill");
  showOfficeLegend(officeLabel, mapFile.round_number, slots);
  fittedState = "BR";
  currentView = { details: (properties) => officeDetails(properties, mapFile, candidatesById, partyOf) };
}

function partySlots(mapFile, partyOf) {
  const municipalitiesByParty = new Map();
  for (const municipality of Object.values(mapFile.municipalities)) {
    const party = partyOf(municipality.most_voted);
    municipalitiesByParty.set(party, (municipalitiesByParty.get(party) ?? 0) + 1);
  }
  const ranked = [...municipalitiesByParty].sort((first, second) => second[1] - first[1]);
  const coloured = ranked.slice(0, PARTIES_COLOURED);
  const others = ranked.slice(PARTIES_COLOURED).reduce((sum, [, count]) => sum + count, 0);
  const colours = distinctPartyColours(
    coloured.map(([party]) => party),
    [OTHER_PARTIES_COLOUR],
  );
  return { coloured, others, colours, colourSlot: new Map(coloured.map(([party], slot) => [party, slot])) };
}

function showOfficeLegend(officeLabel, roundNumber, slots) {
  const rows = slots.coloured.flatMap(([party, count], slot) => legendRow(slots.colours[slot], party, count));
  if (slots.others > 0) {
    rows.push(...legendRow({ colour: OTHER_PARTIES_COLOUR, own: true }, "Outros partidos", slots.others));
  }
  legendElement.replaceChildren(
    textElement("p", `${officeLabel}, ${roundNumber}º turno`, "legend-title"),
    withExplanation(textElement("p", "Partido do mais votado em cada município", "legend-subtitle"), "office_map"),
    ...rows,
  );
}

// `colouring`: { colour, own, closeTo } (party_colours.js). Returns the row, and a note when the colour was swapped.
function legendRow(colouring, label, municipalities) {
  const row = document.createElement("div");
  row.className = "legend-row";
  const swatch = document.createElement("span");
  swatch.className = "swatch";
  swatch.style.background = colouring.colour;
  row.append(swatch, textElement("span", label), textElement("span", `${formatNumber(municipalities)} mun.`));
  if (colouring.own) {
    return [row];
  }
  const closeTo = colouring.closeTo === null ? "com o cinza de \"Outros\"" : `com a do ${colouring.closeTo}`;
  return [row, textElement("p", `${label} em outra cor: a do partido é parecida ${closeTo}`, "legend-note")];
}

function officeDetails(properties, mapFile, candidatesById, partyOf) {
  const lines = [textElement("p", `${properties.municipality_name} (${properties.state_abbreviation})`, "details-title")];
  const municipality = ownValue(mapFile.municipalities, String(properties.ibge_municipality_code));
  if (municipality === undefined) {
    return [...lines, textElement("p", "Sem resultado.")];
  }
  const winner = candidatesById.get(municipality.most_voted);
  const share = municipality.most_voted_votes / municipality.valid_votes;
  lines.push(
    textElement("p", `Mais votado: ${winner?.ballot_name ?? "?"} (${partyOf(municipality.most_voted)})`),
    textElement("p", `${formatNumber(municipality.most_voted_votes)} votos · ${formatShare(share)} dos válidos`),
  );
  const state = ownValue(mapFile.states, properties.state_abbreviation) ?? ownValue(mapFile.states, "BR");
  if (state !== undefined && state.elected.length > 0) {
    const names = state.elected.slice(0, DEPUTY_NAMES_SHOWN).map((id) => candidatesById.get(id)?.ballot_name ?? "?");
    const more = state.elected.length - names.length;
    const moreText = more > 0 ? ` e mais ${more}` : "";
    lines.push(textElement("p", `Eleitos: ${names.join(", ")}${moreText}`, "details-muted"));
  }
  return lines;
}

// `file`: candidates/<id>.json; `roundKey`: "1" or "2"; `colour`: the candidate's (party_colours.js).
export function showCandidateMap(file, roundKey, colour) {
  const ramp = shareRamp(colour);
  clearVotes();
  const votes = ownValue(file.votes_by_municipality, roundKey) ?? {};
  const shares = Object.entries(votes).map(([code, [candidateVotes, validVotes]]) => {
    const share = validVotes > 0 ? candidateVotes / validVotes : 0;
    map.setFeatureState({ ...SOURCE, id: Number(code) }, { has_result: true, share });
    return share;
  });
  const darkEnd = shareScale(shares);
  const state = file.card.state_abbreviation;
  const inRace = state === "BR" ? true : ["==", ["get", "state_abbreviation"], state];
  const steps = ramp.flatMap((colour, step) => [(darkEnd * step) / (ramp.length - 1), colour]);
  map.setPaintProperty("candidate-fill", "fill-color", [
    "case",
    ["boolean", ["feature-state", "has_result"], false],
    ["interpolate", ["linear"], ["to-number", ["feature-state", "share"], 0], ...steps],
    ["case", inRace, ramp[0], NO_DATA_COLOUR],
  ]);
  showLayer("candidate-fill");
  showCandidateLegend(file.card.ballot_name, roundKey, { darkEnd, ramp }, shares.length);
  fittedState = state;
  currentView = { details: (properties) => candidateDetails(properties, votes) };
}

function shareScale(shares) {
  if (shares.length === 0) {
    return 1;
  }
  const sorted = [...shares].sort((first, second) => first - second);
  const percentile = sorted[Math.floor((sorted.length - 1) * 0.95)];
  return Math.max(percentile, 0.01);
}

function showCandidateLegend(ballotName, roundKey, { darkEnd, ramp }, municipalities) {
  const bar = document.createElement("div");
  bar.className = "legend-bar";
  bar.style.background = `linear-gradient(to right, ${ramp.join(", ")})`;
  const labels = document.createElement("div");
  labels.className = "legend-labels";
  labels.append(textElement("span", "0%"), textElement("span", `${formatShare(darkEnd)} ou mais`));
  const subtitle =
    municipalities === 0 ? "Sem votos próprios neste turno" : "Parte dos votos válidos em cada município";
  legendElement.replaceChildren(
    textElement("p", `${ballotName}, ${roundKey}º turno`, "legend-title"),
    withExplanation(textElement("p", subtitle, "legend-subtitle"), "map_share"),
    bar,
    labels,
  );
}

function candidateDetails(properties, votes) {
  const title = textElement("p", `${properties.municipality_name} (${properties.state_abbreviation})`, "details-title");
  const municipality = ownValue(votes, String(properties.ibge_municipality_code));
  if (municipality === undefined) {
    return [title, textElement("p", "Nenhum voto aqui.")];
  }
  const [candidateVotes, validVotes] = municipality;
  const share = validVotes > 0 ? candidateVotes / validVotes : 0;
  return [title, textElement("p", `${formatNumber(candidateVotes)} votos · ${formatShare(share)} dos válidos`)];
}

function showLayer(visibleLayer) {
  for (const layer of ["office-fill", "candidate-fill"]) {
    map.setLayoutProperty(layer, "visibility", layer === visibleLayer ? "visible" : "none");
  }
}

function clearVotes() {
  map.removeFeatureState(SOURCE);
}

export function resizeMap() {
  if (map === null) {
    return;
  }
  map.resize();
  const canvas = map.getCanvas();
  if (canvas.clientWidth < FIT_PADDING.left + FIT_PADDING.right + 40 || canvas.clientHeight < 80) {
    return; // too small to fit Brazil yet (while the page lays out): the next resize fits it
  }
  const bounds = fittedState === "BR" ? null : stateBounds(fittedState);
  map.fitBounds(bounds ?? BRAZIL_BOUNDS, { padding: FIT_PADDING, animate: false });
}

function stateBounds(state) {
  const features = map.querySourceFeatures("municipalities", {
    sourceLayer: LAYER,
    filter: ["==", ["get", "state_abbreviation"], state],
  });
  const bounds = new maplibregl.LngLatBounds();
  for (const feature of features) {
    extendBounds(bounds, feature.geometry.coordinates);
  }
  return bounds.isEmpty() ? null : bounds;
}

function extendBounds(bounds, coordinates) {
  if (typeof coordinates[0] === "number") {
    bounds.extend(coordinates);
    return;
  }
  for (const inner of coordinates) {
    extendBounds(bounds, inner);
  }
}
