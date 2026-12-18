// The graph view (step 13e): a window with the charts of the candidate in focus, opened from the strip ("Ver
// gráficos"). When two candidates are compared, the theme shares show both, side by side.
//
// ECharts (web/vendor/echarts.esm.min.mjs: 1.1 MB, 368 KB gzipped) is loaded the first time the window opens, so
// the page itself never waits for it. Every chart also has its numbers as a table, in text (textContent).
//
// What this file does, function by function:
// 1. openCharts: fills the window, opens it, then draws the charts.
//    - chartsHeading: the title, whose charts they are, the close button.
//    - chartBlocks: the blocks of the charts (a note instead when the candidate has no posts).
//      - themeSharesBlock: the theme shares, of one or two candidates.
//    - chartBlock: one block: heading with its "?", the drawing areas, "Ver os números".
//      - numbersTable: the numbers of the chart as a table.
// 2. drawCharts: loads ECharts, draws each area and follows its size; keeps how to let go of them
//    (releaseDrawn), called when the window closes or is filled again.
//    - listenForClose: the window's "close" event, listened to once.
//    - loadECharts: the library, imported once.

import {
  TOP_LINE_THEMES,
  formatSummary,
  postsOf,
  termEngagement,
  termNetwork,
  themeLabel,
  themeShares,
  themesByWeek,
} from "./chart_data.js";
import {
  formatBarsOption,
  termBarsOption,
  termNetworkOption,
  themeLinesOption,
  themeSharesOption,
} from "./chart_options.js";
import { withExplanation } from "./explanations.js";
import { FORMAT_LABELS, labelOf } from "./labels.js";
import { formatDay, formatNumber, formatShare, textElement } from "./page_text.js";

const ECHARTS_FILE = "./vendor/echarts.esm.min.mjs";
const TOP_SHARE_THEMES = 12;
let echartsLoading = null;
// Lets go of the charts drawn last (their size observer and ECharts instances).
let releaseDrawn = () => {};
const windowsListening = new WeakSet();

// `files`: one or two candidate files; `focus`: the position of the one whose charts are shown; `colours`: each
// file's colour (party_colours.js).
export function openCharts(dialog, { files, themes, focus, colours }) {
  releaseDrawn();
  listenForClose(dialog);
  const file = files[focus];
  const blocks = chartBlocks({ files, colours }, focus, themes);
  dialog.replaceChildren(chartsHeading(dialog, files, focus), ...blocks.map((block) => block.element));
  dialog.showModal();
  drawCharts(dialog, blocks).catch((error) => {
    console.error(error);
    dialog.append(textElement("p", `Erro ao desenhar os gráficos: ${error.message}`, "card-note error"));
  });
}

function chartsHeading(dialog, files, focus) {
  const close = textElement("button", "Fechar", "sources-close");
  close.type = "button";
  close.addEventListener("click", () => dialog.close());
  const heading = document.createElement("div");
  heading.className = "sources-heading";
  const title = document.createElement("div");
  const other = files.length > 1 ? files[1 - focus] : null;
  const whose = other === null ? files[focus].card.ballot_name : `${files[focus].card.ballot_name} (os temas comparados com ${other.card.ballot_name})`;
  title.append(textElement("h2", "Gráficos"), textElement("p", whose, "charts-candidate"));
  heading.append(title, close);
  return heading;
}

function chartBlocks({ files, colours }, focus, themes) {
  const file = files[focus];
  const colour = colours[focus];
  if (postsOf(file).length === 0) {
    const note = textElement("p", "Nenhum post do Instagram coletado para este candidato: os gráficos usam os posts.", "card-note");
    return [{ element: note, options: [] }];
  }
  const terms = termEngagement(file, themes);
  const weeks = themesByWeek(file, themes);
  const formats = formatSummary(file);
  const network = termNetwork(file, themes);
  return [
    chartBlock("chart_term_engagement", "Termos com mais engajamento", [termBarsOption(terms, colour)], {
      header: ["Termo", "Curtidas e comentários", "Posts", "Mediana por post"],
      rows: terms.map((row) => [row.term, formatNumber(row.engagement), formatNumber(row.posts), formatNumber(row.median)]),
    }),
    themeSharesBlock(files.map((candidate, index) => ({ candidate, colour: colours[index] })), themes),
    chartBlock("chart_theme_weeks", `Os ${TOP_LINE_THEMES} temas mais frequentes, semana a semana`, [themeLinesOption(weeks)], {
      header: ["Semana de", ...weeks.lines.map((line) => line.label)],
      rows: weeks.weeks.map((week, index) => [formatDay(week), ...weeks.lines.map((line) => String(line.counts[index]))]),
    }),
    chartBlock("chart_formats", "Formatos: quantos posts e quanto engajamento", ["posts", "median"].map((key) => formatBarsOption(formats, key, colour)), {
      header: ["Formato", "Posts", "Mediana de curtidas e comentários"],
      rows: formats.map((row) => [labelOf(FORMAT_LABELS, row.format), formatNumber(row.posts), formatNumber(row.median)]),
    }),
    chartBlock("chart_term_network", "Termos que aparecem juntos", [termNetworkOption(network, colour)], {
      header: ["Termo", "Termo", "Juntos em (posts e anúncios)"],
      rows: network.links.map((link) => [link.source, link.target, formatNumber(link.items)]),
    }),
  ];
}

// The themes found in most posts of either candidate; each candidate's share of posts with each.
// `coloured`: [{ candidate, colour }], one per candidate file.
function themeSharesBlock(coloured, themes) {
  const shown = coloured.filter(({ candidate }) => postsOf(candidate).length > 0);
  const sharesList = shown.map(({ candidate }) => themeShares(candidate).shares);
  const largest = (key) => Math.max(...sharesList.map((shares) => shares.get(key) ?? 0));
  const keys = [...new Set(sharesList.flatMap((shares) => [...shares.keys()]))]
    .sort((first, second) => largest(second) - largest(first))
    .slice(0, TOP_SHARE_THEMES);
  const labels = keys.map((key) => themeLabel(themes, key));
  const columns = shown.map(({ candidate, colour }, index) => ({
    name: candidate.card.ballot_name,
    colour,
    shares: keys.map((key) => sharesList[index].get(key) ?? 0),
  }));
  return chartBlock("chart_theme_shares", "Temas: parte dos posts", [themeSharesOption(labels, columns)], {
    header: ["Tema", ...columns.map((column) => column.name)],
    rows: labels.map((label, row) => [label, ...columns.map((column) => formatShare(column.shares[row]))]),
  });
}

function chartBlock(explanationKey, title, options, table) {
  const element = document.createElement("section");
  element.className = "chart-block";
  const areas = options.map(() => {
    const area = document.createElement("div");
    area.className = "chart-area";
    return area;
  });
  const row = document.createElement("div");
  row.className = "chart-row";
  row.append(...areas);
  const numbers = document.createElement("details");
  numbers.append(textElement("summary", "Ver os números"), numbersTable(table));
  element.append(withExplanation(textElement("h3", title), explanationKey), row, numbers);
  element.classList.toggle("chart-network", explanationKey === "chart_term_network");
  return { element, areas, options };
}

function numbersTable({ header, rows }) {
  const table = document.createElement("table");
  table.className = "chart-numbers";
  const head = document.createElement("tr");
  head.append(...header.map((cell) => textElement("th", cell)));
  const body = rows.map((cells) => {
    const line = document.createElement("tr");
    line.append(...cells.map((cell) => textElement("td", cell)));
    return line;
  });
  table.append(head, ...body);
  return table;
}

async function drawCharts(dialog, blocks) {
  const echarts = await loadECharts();
  if (!dialog.open) {
    return;
  }
  const charts = blocks.flatMap((block) =>
    block.options.map((option, index) => {
      const chart = echarts.init(block.areas[index], null, { renderer: "canvas" });
      chart.setOption(option);
      return chart;
    }),
  );
  const observer = new ResizeObserver(() => charts.forEach((chart) => chart.resize()));
  blocks.forEach((block) => block.areas?.forEach((area) => observer.observe(area)));
  releaseDrawn = () => {
    observer.disconnect();
    charts.forEach((chart) => chart.dispose());
    releaseDrawn = () => {};
  };
}

// The "close" event comes a moment after the window closes: if it was opened again meanwhile, the charts on
// screen are the new ones, and they stay.
function listenForClose(dialog) {
  if (windowsListening.has(dialog)) {
    return;
  }
  windowsListening.add(dialog);
  dialog.addEventListener("close", () => {
    if (!dialog.open) {
      releaseDrawn();
    }
  });
}

function loadECharts() {
  echartsLoading ??= import(ECHARTS_FILE);
  return echartsLoading;
}
