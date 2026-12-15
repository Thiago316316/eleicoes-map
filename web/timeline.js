// The timeline at the bottom (step 13d): a movable day over the candidate's timeline, the filters,
// the sums at that day and the ranked items. The numbers come from the WASM module (site_data.md §9);
// this file only draws them.
//
// What this file does, function by function:
// 1. showTimeline: reads the candidate (and the one compared, if any) into the WASM module, builds the
//    controls, draws the first day. When comparing, the days cover both timelines, the sums show both
//    candidates, and the ranked items are those of the candidate in focus.
//    - loadEngine: starts the WASM module once.
//    - fillSelect: the options of one filter.
//    - presentThemes / presentFormats: the themes and formats the candidate's items have.
// 2. drawTrack: the campaign periods and the mentions per day (a bar each), under the slider.
// 3. drawDay: asks the module for the chosen day and filters, then draws the answer.
//    - comparisonKey: when comparing, which colour is which candidate, and whose items are listed.
//    - drawSums: the numbers at that day, one value per candidate (coloured when comparing).
//    - showMoreButton: shows or hides the ranked items past the first 5.
//    - rankedEntry: one ranked item.
//      - postLines / adLines: what is shown of a post, of an ad.
//        - externalLink: a link out of the site, with a warning of where it goes (rule #12.7).
// 4. hideTimeline: frees the module's copies of the candidates.

import init, { CandidateTimeline } from "./wasm/site_engine.js";
import { SIDES } from "./compare.js";
import { withExplanation } from "./explanations.js";
import { FORMAT_LABELS, PLATFORM_LABELS, RANKING_LABELS, labelOf } from "./labels.js";
import {
  dayNumber,
  dayRange,
  formatCompact,
  formatDay,
  formatNumber,
  formatRange,
  formatReaisRange,
  ownValue,
  textElement,
} from "./page_text.js";

const RANKED_ITEMS = 10;
// Ranked items shown before "Ver mais" (the rest stay hidden until asked for).
const ITEMS_SHOWN_FIRST = 5;
const INSTAGRAM_LINK_START = "https://www.instagram.com/";
// The Ad Library page of one ad, built from its numeric id only (decided 14/12/2026, site_data.md §8 point 5).
const AD_LIBRARY_LINK_START = "https://www.facebook.com/ads/library/?id=";
const AD_ID_PATTERN = /^\d{1,25}$/u;
const PERIOD_LABELS = {
  before_campaign: "Pré-campanha",
  campaign_round_1: "Campanha do 1º turno",
  between_rounds: "Entre os turnos",
};

let engineReady = null;
// The candidate's timeline first, then the compared candidate's, if any.
let timelines = [];
let linkWarningCount = 0;

function loadEngine() {
  engineReady ??= init();
  return engineReady;
}

// `elements`: the timeline's parts in index.html; `file` and `fileText`: the candidate's file, parsed and as
// read; `settings` and `settingsText`: settings.json, the same; `compared`: `{ file, fileText }` of a second
// candidate, or null; `focus`: 0 or 1, whose items are ranked.
export async function showTimeline(elements, options) {
  const { file, fileText, settings, settingsText, themes, compared = null, focus = 0 } = options;
  hideTimeline(elements);
  await loadEngine();
  const files = compared === null ? [file] : [file, compared.file];
  timelines = [new CandidateTimeline(fileText, settingsText)];
  if (compared !== null) {
    timelines.push(new CandidateTimeline(compared.fileText, settingsText));
  }
  const focused = Math.min(focus, files.length - 1);
  const firstDay = files.map((candidateFile) => candidateFile.timeline_start).sort()[0];
  const lastDay = files.map((candidateFile) => candidateFile.timeline_end).sort().at(-1);
  const days = dayRange(firstDay, lastDay);
  elements.slider.min = "0";
  elements.slider.max = String(days.length - 1);
  elements.slider.value = String(days.length - 1);
  fillSelect(elements.ranking, Object.entries(RANKING_LABELS), null);
  fillSelect(elements.theme, presentThemes(files[focused], themes), "Todos os temas");
  fillSelect(elements.format, presentFormats(files[focused]), "Todos os formatos");
  drawTrack(elements.track, days, files[focused], settings);
  let pending = false;
  const redraw = () => {
    if (!pending) {
      pending = true;
      requestAnimationFrame(() => {
        pending = false;
        drawDay(elements, days, { files, focused });
      });
    }
  };
  elements.controller = new AbortController();
  elements.showingAll = false;
  elements.more.addEventListener(
    "click",
    () => {
      elements.showingAll = !elements.showingAll;
      drawDay(elements, days, { files, focused });
    },
    { signal: elements.controller.signal },
  );
  for (const control of [elements.slider, elements.ranking, elements.theme, elements.format]) {
    control.addEventListener("input", redraw, { signal: elements.controller.signal });
  }
  elements.container.hidden = false;
  drawDay(elements, days, { files, focused });
}

function fillSelect(select, keysAndLabels, allLabel) {
  const options = keysAndLabels.map(([key, label]) => {
    const option = textElement("option", label);
    option.value = key;
    return option;
  });
  if (allLabel !== null) {
    const all = textElement("option", allLabel);
    all.value = "";
    options.unshift(all);
  }
  select.replaceChildren(...options);
}

function presentThemes(file, themes) {
  const keys = new Set(file.items.flatMap((item) => item.themes ?? []));
  return [...keys]
    .map((key) => [key, ownValue(themes.themes, key)?.label ?? key])
    .sort((first, second) => first[1].localeCompare(second[1], "pt-BR"));
}

function presentFormats(file) {
  const keys = new Set(file.items.filter((item) => item.kind === "post").map((item) => item.format));
  return [...keys].map((key) => [key, labelOf(FORMAT_LABELS, key)]);
}

function drawTrack(track, days, file, settings) {
  const first = dayNumber(days[0]);
  const span = Math.max(1, days.length - 1);
  const percentOf = (day) => Math.max(0, Math.min(100, ((dayNumber(day) - first) / span) * 100));
  const marks = [];
  for (const [period, [firstDay, lastDay]] of Object.entries(settings.periods)) {
    if (lastDay >= days[0] && firstDay <= days[days.length - 1]) {
      const band = textElement("span", labelOf(PERIOD_LABELS, period), `period period-${period}`);
      band.style.left = `${percentOf(firstDay)}%`;
      band.style.width = `${percentOf(lastDay) - percentOf(firstDay)}%`;
      marks.push(band);
    }
  }
  const counts = Object.entries(file.mentions_by_day);
  const highest = Math.max(1, ...counts.map(([, count]) => count));
  for (const [day, count] of counts) {
    const bar = document.createElement("span");
    bar.className = "mention-bar";
    bar.title = `${formatDay(day)}: ${formatNumber(count)} menções`;
    bar.style.left = `${percentOf(day)}%`;
    bar.style.height = `${(count / highest) * 100}%`;
    marks.push(bar);
  }
  track.replaceChildren(...marks);
}

function drawDay(elements, days, { files, focused }) {
  const day = days[Number(elements.slider.value)];
  elements.dayLabel.textContent = formatDay(day);
  const query = {
    day,
    ranking: elements.ranking.value,
    theme: elements.theme.value || null,
    format: elements.format.value || null,
    limit: RANKED_ITEMS,
  };
  const views = timelines.map((candidateTimeline) => JSON.parse(candidateTimeline.day_view(JSON.stringify(query))));
  drawSums(elements.sums, views.map((view) => view.sums));
  if (files.length > 1) {
    elements.sums.prepend(comparisonKey(files, focused));
  }
  const entries = views[focused].ranking.map((ranked) => rankedEntry(files[focused], ranked));
  for (const entry of entries.slice(ITEMS_SHOWN_FIRST)) {
    entry.hidden = !elements.showingAll;
  }
  if (entries.length === 0) {
    entries.push(textElement("li", "Nada para este dia com estes filtros.", "card-note"));
  }
  elements.ranked.replaceChildren(...entries);
  showMoreButton(elements, entries.length - ITEMS_SHOWN_FIRST);
}

// `hiddenCount`: how many items are past the first ones; no button when none.
function showMoreButton(elements, hiddenCount) {
  elements.more.hidden = hiddenCount <= 0;
  elements.more.textContent = elements.showingAll ? "Ver menos" : `Ver mais (${hiddenCount})`;
  elements.more.setAttribute("aria-expanded", String(elements.showingAll));
}

// Above the sums when comparing: which colour is which candidate, and whose items are listed below.
function comparisonKey(files, focused) {
  const key = document.createElement("div");
  key.className = "comparison-key";
  files.forEach((candidateFile, side) => {
    const entry = document.createElement("span");
    entry.className = `comparison-key-entry compare-${SIDES[side]}`;
    const swatch = document.createElement("span");
    swatch.className = "compare-swatch-inline";
    entry.append(swatch, textElement("span", candidateFile.card.ballot_name));
    key.append(entry);
  });
  key.append(textElement("span", `Itens listados: ${files[focused].card.ballot_name}`, "comparison-key-focus"));
  return key;
}

// `sumsList`: one `sums` per candidate (one, or two when comparing).
function drawSums(container, sumsList) {
  const comparing = sumsList.length > 1;
  const sum = (label, format, explanationKey) => {
    const box = document.createElement("div");
    box.className = comparing ? "sum sum-compared" : "sum";
    const values = sumsList.map(format).map((text, side) =>
      textElement("span", text, comparing ? `sum-value compare-${SIDES[side]}` : "sum-value"),
    );
    box.append(...values, withExplanation(textElement("span", label, "sum-label"), explanationKey));
    return box;
  };
  container.replaceChildren(
    sum("posts até o dia", (sums) => formatNumber(sums.posts), "posts_by_day"),
    sum("anúncios próprios", (sums) => `${formatNumber(sums.own_ads)} (${formatNumber(sums.own_ads_running)} no ar)`, "own_ads_by_day"),
    sum("gasto nos anúncios", (sums) => formatReaisRange(sums.spend_reais), "spend_by_day"),
    sum("visualizações (estimadas)", (sums) => formatCompact(sums.views), "estimated_counts"),
    sum("curtidas (estimadas)", (sums) => formatCompact(sums.likes), "estimated_counts"),
    sum("comentários (estimados)", (sums) => formatCompact(sums.comments), "estimated_counts"),
    sum("menções em anúncios de outros", (sums) => formatNumber(sums.mentions), "mentions_by_day"),
  );
}


function rankedEntry(file, ranked) {
  const item = file.items[ranked.item];
  const entry = document.createElement("li");
  entry.className = "ranked-item";
  const lines = item.kind === "post" ? postLines(file, item, ranked) : adLines(item);
  const text = item.text === null ? null : file.texts[item.text];
  if (typeof text === "string") {
    lines.push(textElement("p", text, "item-text"));
  }
  entry.append(...lines);
  return entry;
}

function postLines(file, item, ranked) {
  const account = file.accounts[item.account];
  const heading = `${labelOf(FORMAT_LABELS, item.format)} · ${formatDay(item.uploaded_at)} · @${account?.username ?? "?"}`;
  const counts = [
    ranked.views === null ? null : `${formatCompact(ranked.views)} visualizações`,
    ranked.likes === null ? null : `${formatCompact(ranked.likes)} curtidas`,
    ranked.comments === null ? null : `${formatCompact(ranked.comments)} comentários`,
  ].filter((part) => part !== null);
  const countsLine = document.createElement("p");
  countsLine.className = "item-counts item-counts-post";
  countsLine.append(textElement("span", counts.join(" · "), "count-values"), textElement("span", "estimado neste dia", "count-note"));
  const lines = [textElement("p", heading, "item-heading"), countsLine];
  if (typeof item.permalink === "string" && item.permalink.startsWith(INSTAGRAM_LINK_START)) {
    lines.push(externalLink(item.permalink, "Abrir no Instagram", "Abre a página do post no Instagram, fora deste site."));
  }
  return lines;
}

function adLines(item) {
  const stop = item.delivery_stop === null ? "no ar na coleta" : formatDay(item.delivery_stop);
  const platforms = item.platforms.map((platform) => labelOf(PLATFORM_LABELS, platform)).join(", ");
  const estimated = item.spend_estimated ? " (estimativa da Meta em reais)" : "";
  const lines = [
    textElement("p", `Anúncio · ${formatDay(item.delivery_start)} a ${stop}`, "item-heading"),
    textElement(
      "p",
      `Gasto ${formatReaisRange(item.spend_reais)}${estimated} · ${formatRange(item.impressions)} impressões · ${platforms}`,
      "item-counts",
    ),
  ];
  if (typeof item.ad_id === "string" && AD_ID_PATTERN.test(item.ad_id)) {
    const warning = "Abre a página do anúncio na Biblioteca de Anúncios da Meta (facebook.com), fora deste site.";
    lines.push(externalLink(`${AD_LIBRARY_LINK_START}${item.ad_id}`, "Ver na Biblioteca de Anúncios", warning));
  }
  return lines;
}

// The link opens in a new tab, without telling the other site where the visitor came from; the warning is
// shown under it and read by screen readers with it.
function externalLink(address, label, warning) {
  const block = document.createElement("p");
  block.className = "item-link-block";
  const link = textElement("a", `${label} ↗`, "item-link");
  link.href = address;
  link.rel = "noopener noreferrer";
  link.referrerPolicy = "no-referrer";
  link.target = "_blank";
  link.title = warning;
  const note = textElement("span", warning, "item-link-warning");
  linkWarningCount += 1;
  note.id = `link-warning-${linkWarningCount}`;
  link.setAttribute("aria-describedby", note.id);
  block.append(link, note);
  return block;
}

export function hideTimeline(elements) {
  elements.controller?.abort();
  elements.container.hidden = true;
  for (const candidateTimeline of timelines) {
    candidateTimeline.free();
  }
  timelines = [];
}
