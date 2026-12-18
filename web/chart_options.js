// The ECharts options of the graph view (step 13e), one builder per chart, from chart_data.js's numbers.
//
// Rules kept by every chart (docs/CORRELATIONS.md §3, the dataviz checks):
// - one value axis per chart (no second scale); thin bars with a rounded data end; 2 px lines; markers of 8 px;
// - one hue for one series: the candidate's colour (their party's, party_colours.js); the themes' lines in a fixed order of colours checked for colour-blind readers
//   (worst pair ΔE 7.3, so each line also has its own marker shape, shown in the legend);
// - text in the page's text colours, never in a series colour; recessive grid and axes;
// - tooltips drawn on the canvas (`renderMode: "richText"`): no HTML is ever made from the data.
//
// What this file does, function by function:
// 1. baseOption: what every chart shares (text, tooltip, the description read by screen readers).
// 2. termBarsOption: the terms with most engagement, ranked bars.
// 3. themeSharesOption: the share of posts per theme, one series per candidate, each in their colour.
// 4. themeLinesOption: posts per week of each theme, the campaign shaded.
//    - themeLine: one theme's line (the first one carries the campaign's shading).
// 5. formatBarsOption: one value per format (posts, or median engagement).
// 6. termNetworkOption: the terms found together, a network laid on a circle.
//    - rankedBarsLayout: the shared axes of the horizontal bar charts.

import { FORMAT_LABELS, labelOf } from "./labels.js";
import { formatCompact, formatDay, formatNumber, formatShare } from "./page_text.js";

const TEXT = "#ecece8";
const MUTED = "#b3b4ae";
const GRID = "#3a3c42";
const RAISED = "#2a2c31";
const CONTROL = "#d4a72c";
export const THEME_LINE_COLOURS = ["#6aabf1", "#e69f00", "#d66fc0", "#ecece8", "#3a9a5b"];
const THEME_LINE_SYMBOLS = ["circle", "rect", "triangle", "diamond", "roundRect"];
const CAMPAIGN = ["2026-08-16", "2026-10-25"];
const FONT = 'system-ui, -apple-system, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif';

function baseOption(description) {
  return {
    backgroundColor: "transparent",
    animationDuration: 300,
    textStyle: { color: TEXT, fontFamily: FONT, fontSize: 13 },
    aria: { enabled: true, label: { description } },
    tooltip: {
      renderMode: "richText",
      backgroundColor: RAISED,
      borderColor: CONTROL,
      textStyle: { color: TEXT, fontSize: 13 },
    },
  };
}

function rankedBarsLayout(names) {
  return {
    grid: { left: 8, right: 56, top: 8, bottom: 8, containLabel: true },
    xAxis: {
      type: "value",
      axisLabel: { color: MUTED, formatter: formatCompact },
      splitLine: { lineStyle: { color: GRID } },
    },
    yAxis: {
      type: "category",
      inverse: true,
      data: names,
      axisLabel: { color: TEXT, width: 180, overflow: "truncate" },
      axisLine: { lineStyle: { color: GRID } },
      axisTick: { show: false },
    },
  };
}

// `colour`: the candidate's, here and in the builders below.
export function termBarsOption(rows, colour) {
  const description = `Termos com mais engajamento nos posts: ${rows
    .slice(0, 5)
    .map((row) => `${row.term}, ${formatNumber(row.engagement)}`)
    .join("; ")}.`;
  return {
    ...baseOption(description),
    ...rankedBarsLayout(rows.map((row) => row.term)),
    tooltip: {
      ...baseOption("").tooltip,
      trigger: "axis",
      axisPointer: { type: "shadow" },
      formatter: ([point]) => {
        const row = rows[point.dataIndex];
        const lines = [`Curtidas e comentários: ${formatNumber(row.engagement)}`, `Posts: ${formatNumber(row.posts)}`];
        return [row.term, ...lines, `Mediana por post: ${formatNumber(row.median)}`].join("\n");
      },
    },
    series: [
      {
        type: "bar",
        data: rows.map((row) => row.engagement),
        barMaxWidth: 16,
        itemStyle: { color: colour, borderRadius: [0, 4, 4, 0] },
        label: { show: true, position: "right", color: MUTED, formatter: ({ value }) => formatCompact(value) },
      },
    ],
  };
}

// `columns`: [{ name, colour, shares: [per theme] }] (one or two candidates); `labels`: the themes' names.
export function themeSharesOption(labels, columns) {
  const description = `Parte dos posts com cada tema: ${columns.map((column) => column.name).join(" e ")}.`;
  return {
    ...baseOption(description),
    ...rankedBarsLayout(labels),
    // Room above the bars for the legend, when there are two candidates.
    grid: { ...rankedBarsLayout(labels).grid, top: columns.length > 1 ? 36 : 8 },
    xAxis: { ...rankedBarsLayout(labels).xAxis, axisLabel: { color: MUTED, formatter: formatShare } },
    legend: { show: columns.length > 1, top: 0, textStyle: { color: TEXT } },
    tooltip: {
      ...baseOption("").tooltip,
      trigger: "axis",
      axisPointer: { type: "shadow" },
      formatter: (points) =>
        [labels[points[0].dataIndex], ...points.map((point) => `${point.seriesName}: ${formatShare(point.value)}`)].join("\n"),
    },
    series: columns.map((column) => ({
      type: "bar",
      name: column.name,
      data: column.shares,
      barMaxWidth: 14,
      barGap: "15%",
      itemStyle: { color: column.colour, borderRadius: [0, 4, 4, 0] },
      label: { show: columns.length === 1, position: "right", color: MUTED, formatter: ({ value }) => formatShare(value) },
    })),
  };
}

export function themeLinesOption({ weeks, lines }) {
  const description = `Posts por semana dos temas mais frequentes: ${lines.map((line) => line.label).join(", ")}.`;
  return {
    ...baseOption(description),
    grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
    legend: { top: 0, textStyle: { color: TEXT }, itemWidth: 18 },
    tooltip: {
      ...baseOption("").tooltip,
      trigger: "axis",
      formatter: (points) =>
        [`Semana de ${formatDay(weeks[points[0].dataIndex])}`, ...points.map((point) => `${point.seriesName}: ${point.value}`)].join("\n"),
    },
    xAxis: {
      type: "category",
      data: weeks,
      axisLabel: { color: MUTED, formatter: (week) => formatDay(week).slice(0, 5) },
      axisLine: { lineStyle: { color: GRID } },
    },
    yAxis: { type: "value", name: "posts", nameTextStyle: { color: MUTED }, axisLabel: { color: MUTED }, splitLine: { lineStyle: { color: GRID } } },
    series: lines.map((line, index) => themeLine(line, index, weeks)),
  };
}

function themeLine(line, index, weeks) {
  const series = {
    type: "line",
    name: line.label,
    data: line.counts,
    color: THEME_LINE_COLOURS[index],
    lineStyle: { width: 2 },
    symbol: THEME_LINE_SYMBOLS[index],
    symbolSize: 8,
  };
  if (index === 0) {
    const area = CAMPAIGN.map((day) => weeks.findLastIndex((week) => week <= day));
    series.markArea = {
      silent: true,
      itemStyle: { color: "rgba(212, 167, 44, 0.08)" },
      label: { color: MUTED, position: "insideTop" },
      data: [[{ name: "Campanha", xAxis: area[0] }, { xAxis: area[1] }]],
    };
  }
  return series;
}

// `key`: "posts" or "median"; one chart each, so each has one scale.
export function formatBarsOption(rows, key, colour) {
  const names = rows.map((row) => labelOf(FORMAT_LABELS, row.format));
  const what = key === "posts" ? "Posts" : "Mediana de curtidas e comentários";
  return {
    ...baseOption(`${what} por formato: ${rows.map((row, index) => `${names[index]}, ${formatNumber(row[key])}`).join("; ")}.`),
    title: { text: key === "posts" ? "Posts" : "Mediana de curtidas e comentários por post", textStyle: { color: TEXT, fontSize: 13 } },
    grid: { left: 8, right: 8, top: 48, bottom: 8, containLabel: true },
    tooltip: { ...baseOption("").tooltip, trigger: "axis", axisPointer: { type: "shadow" }, valueFormatter: formatNumber },
    xAxis: { type: "category", data: names, axisLabel: { color: TEXT }, axisLine: { lineStyle: { color: GRID } }, axisTick: { show: false } },
    yAxis: { type: "value", axisLabel: { color: MUTED, formatter: formatCompact }, splitLine: { lineStyle: { color: GRID } } },
    series: [
      {
        type: "bar",
        name: what,
        data: rows.map((row) => row[key]),
        barMaxWidth: 40,
        itemStyle: { color: colour, borderRadius: [4, 4, 0, 0] },
        label: { show: true, position: "top", color: MUTED, formatter: ({ value }) => formatCompact(value) },
      },
    ],
  };
}

export function termNetworkOption({ nodes, links }, colour) {
  const largest = Math.max(1, ...nodes.map((node) => node.items));
  const strongest = Math.max(1, ...links.map((link) => link.items));
  return {
    ...baseOption(`Rede dos ${nodes.length} termos mais frequentes: ligados quando aparecem juntos no mesmo post ou anúncio.`),
    tooltip: {
      ...baseOption("").tooltip,
      formatter: ({ dataType, data }) =>
        dataType === "edge"
          ? `${data.source} + ${data.target}\nJuntos em ${formatNumber(data.value)} posts e anúncios`
          : `${data.name}\nEm ${formatNumber(data.value)} posts e anúncios`,
    },
    series: [
      {
        type: "graph",
        // A circle, most frequent term first: the same picture on every open, always inside its box.
        layout: "circular",
        circular: { rotateLabel: true },
        top: 130,
        bottom: 130,
        left: 180,
        right: 180,
        label: { show: true, color: TEXT, position: "right" },
        emphasis: { focus: "adjacency", lineStyle: { width: 4 } },
        itemStyle: { color: colour, borderColor: "#212226", borderWidth: 2 },
        lineStyle: { color: MUTED, opacity: 0.5, curveness: 0.1 },
        data: nodes.map((node) => ({ name: node.term, value: node.items, symbolSize: 10 + 30 * Math.sqrt(node.items / largest) })),
        links: links.map((link) => ({ ...link, value: link.items, lineStyle: { width: 1 + 5 * (link.items / strongest) } })),
      },
    ],
  };
}
