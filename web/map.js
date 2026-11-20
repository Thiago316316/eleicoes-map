// The first map (step 8b): every municipality coloured by the share of the
// most voted candidate in the 2026 presidential 2nd round.
//
// Two files, joined here in the browser on `ibge_municipality_code`:
// - tiles/municipalities_2025.pmtiles: the shapes (built by ingest-ibge);
// - results/president_2026_round_2.json: the votes (built by build-site).
//
// Rule #12: text from the data is only ever set with `textContent`, never as
// HTML, so a name can't inject markup.

import * as maplibregl from "./vendor/maplibre-gl.mjs";

const TILES_URL = new URL("tiles/municipalities_2025.pmtiles", document.baseURI).href;
const RESULTS_URL = "results/president_2026_round_2.json";
const LAYER = "municipalities"; // the tippecanoe layer name (ingest-ibge/src/tiles.rs)

// First candidate (most voted) red, second blue; white = 50/50.
const FIRST_COLOUR = "#b2182b";
const SECOND_COLOUR = "#2166ac";
const NO_DATA_COLOUR = "#d0d0cc";

const numberFormat = new Intl.NumberFormat("pt-BR");
const percentFormat = new Intl.NumberFormat("pt-BR", { style: "percent", maximumFractionDigits: 1 });

// `pmtiles` is the global defined by vendor/pmtiles.js. The protocol lets
// MapLibre read tiles from one .pmtiles file with HTTP Range requests.
const protocol = new pmtiles.Protocol();
maplibregl.addProtocol("pmtiles", protocol.tile);

const map = new maplibregl.Map({
  container: "map",
  center: [-53, -15],
  zoom: 3.4,
  minZoom: 2,
  maxBounds: [
    [-100, -45],
    [-10, 15],
  ],
  attributionControl: { customAttribution: "Votos: TSE · Malha municipal: IBGE" },
  style: {
    version: 8,
    sources: {
      municipalities: {
        type: "vector",
        url: `pmtiles://${TILES_URL}`,
        // Use the IBGE code as each feature's id, so we can attach the votes
        // to it with setFeatureState.
        promoteId: { [LAYER]: "ibge_municipality_code" },
      },
    },
    layers: [
      { id: "background", type: "background", paint: { "background-color": "#898989" } },
      {
        id: "municipalities-fill",
        type: "fill",
        source: "municipalities",
        "source-layer": LAYER,
        paint: {
          "fill-color": [
            "case",
            ["boolean", ["feature-state", "has_result"], false],
            [
              "interpolate",
              ["linear"],
              ["feature-state", "first_share"],
              0.2, SECOND_COLOUR,
              0.5, "#f7f7f7",
              0.8, FIRST_COLOUR,
            ],
            NO_DATA_COLOUR,
          ],
        },
      },
      {
        id: "municipalities-border",
        type: "line",
        source: "municipalities",
        "source-layer": LAYER,
        paint: {
          "line-color": "#ffffff",
          // Borders only once zoomed in; at country level they would hide the colours.
          "line-width": ["interpolate", ["linear"], ["zoom"], 4, 0, 6, 0.3, 10, 1],
        },
      },
      {
        id: "municipalities-hover",
        type: "line",
        source: "municipalities",
        "source-layer": LAYER,
        paint: {
          "line-color": "#1d1d1b",
          "line-width": ["case", ["boolean", ["feature-state", "hover"], false], 2, 0],
        },
      },
    ],
  },
});
map.addControl(new maplibregl.NavigationControl({ showCompass: false }));

map.on("load", async () => {
  const response = await fetch(RESULTS_URL);
  if (!response.ok) {
    showMessage(`Não foi possível carregar os resultados (${response.status}).`);
    return;
  }
  const results = await response.json();
  showLegend(results.candidates);

  for (const [code, votes] of Object.entries(results.votes_by_municipality)) {
    const total = votes.reduce((sum, count) => sum + count, 0);
    map.setFeatureState(
      { source: "municipalities", sourceLayer: LAYER, id: Number(code) },
      { has_result: total > 0, first_share: total > 0 ? votes[0] / total : 0 },
    );
  }
  watchHover(results);
});

function watchHover(results) {
  let hoveredCode = null;
  const setHover = (code, hover) => {
    if (code !== null) {
      map.setFeatureState({ source: "municipalities", sourceLayer: LAYER, id: code }, { hover });
    }
  };

  map.on("mousemove", "municipalities-fill", (event) => {
    const feature = event.features[0];
    if (feature.id !== hoveredCode) {
      setHover(hoveredCode, false);
      hoveredCode = feature.id;
      setHover(hoveredCode, true);
      showDetails(feature.properties, results);
    }
    map.getCanvas().style.cursor = "pointer";
  });
  map.on("mouseleave", "municipalities-fill", () => {
    setHover(hoveredCode, false);
    hoveredCode = null;
    map.getCanvas().style.cursor = "";
  });
}

function showLegend(candidates) {
  const legend = document.getElementById("legend");
  const bar = document.createElement("div");
  bar.className = "legend-bar";
  bar.style.background = `linear-gradient(to right, ${SECOND_COLOUR}, #f7f7f7, ${FIRST_COLOUR})`;
  // Names above the bar, shares below: blue end = 80%+ for the second
  // candidate, white = 50/50, red end = 80%+ for the first.
  const names = document.createElement("div");
  names.className = "legend-labels legend-names";
  names.append(textElement("span", candidates[1].ballot_name), textElement("span", candidates[0].ballot_name));
  const shares = document.createElement("div");
  shares.className = "legend-labels";
  shares.append(textElement("span", "80%+"), textElement("span", "50%"), textElement("span", "80%+"));
  legend.replaceChildren(names, bar, shares);
}

function showDetails(properties, results) {
  const details = document.getElementById("details");
  const title = textElement(
    "p",
    `${properties.municipality_name} (${properties.state_abbreviation})`,
  );
  title.className = "municipality-name";
  // Object.hasOwn: only the JSON's own keys count. A plain `[code]` lookup with a
  // key like "__proto__" would return the built-in prototype instead of undefined.
  const votesByMunicipality = results.votes_by_municipality;
  const code = String(properties.ibge_municipality_code);
  const votes = Object.hasOwn(votesByMunicipality, code) ? votesByMunicipality[code] : undefined;
  if (votes === undefined) {
    details.replaceChildren(title, textElement("p", "Sem resultado."));
    return;
  }
  const total = votes.reduce((sum, count) => sum + count, 0);
  const rows = results.candidates.map((candidate, position) => {
    const row = document.createElement("div");
    row.className = "candidate-row";
    const name = document.createElement("span");
    const swatch = document.createElement("span");
    swatch.className = "swatch";
    swatch.style.background = position === 0 ? FIRST_COLOUR : SECOND_COLOUR;
    name.append(swatch, document.createTextNode(`${candidate.ballot_name} (${candidate.party_abbreviation})`));
    const share = total > 0 ? votes[position] / total : 0;
    row.append(name, textElement("span", `${percentFormat.format(share)} · ${numberFormat.format(votes[position])}`));
    return row;
  });
  details.replaceChildren(title, ...rows);
}

function showMessage(message) {
  document.getElementById("details").replaceChildren(textElement("p", message));
}

function textElement(tag, text) {
  const element = document.createElement(tag);
  element.textContent = text;
  return element;
}
