// Shared helpers of the page (step 13d): elements with text only, number and date formats,
// reading the site's JSON files, and the Portuguese labels of the data's keys.
//
// What this file does, function by function:
// 1. textElement: an element whose text is set with textContent (rule #12: never as HTML).
// 2. fetchSiteFile / fetchSiteText: one file of the site, refused unless it is version 1 (site_data.md §1).
//    - checkVersion: the version check.
// 3. ownValue: a key's value only when the object has it itself (a "__proto__" key gives undefined).
// 4. formatNumber, formatShare, formatCompact, formatReais, formatRange, formatReaisRange, formatDay:
//    numbers, shares, ranges and days as a Brazilian reader writes them.
// 5. dayRange / dayNumber / dayFromNumber: the days of the timeline, in UTC like every date of the data.

export const SITE_DATA_VERSION = 1;

export function textElement(tag, text, className) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (className) {
    element.className = className;
  }
  return element;
}

export async function fetchSiteText(path) {
  const response = await fetch(path);
  if (!response.ok) {
    throw new Error(`não foi possível carregar ${path} (${response.status})`);
  }
  return response.text();
}

export async function fetchSiteFile(path) {
  const parsed = JSON.parse(await fetchSiteText(path));
  checkVersion(parsed, path);
  return parsed;
}

export function checkVersion(parsed, path) {
  if (parsed === null || parsed.version !== SITE_DATA_VERSION) {
    throw new Error(`${path}: versão de dados desconhecida`);
  }
}

export function ownValue(object, key) {
  return object !== null && Object.hasOwn(object, key) ? object[key] : undefined;
}

const numberFormat = new Intl.NumberFormat("pt-BR");
const shareFormat = new Intl.NumberFormat("pt-BR", { style: "percent", maximumFractionDigits: 1 });
const compactFormat = new Intl.NumberFormat("pt-BR", { notation: "compact", maximumFractionDigits: 1 });

export function formatNumber(value) {
  return value === null || value === undefined ? "—" : numberFormat.format(value);
}

export function formatShare(value) {
  return value === null || value === undefined ? "—" : shareFormat.format(value);
}

export function formatCompact(value) {
  return value === null || value === undefined ? "—" : compactFormat.format(value);
}

export function formatReais(value) {
  return `R$ ${formatCompact(value)}`;
}

// Meta gives ranges, never one number: both ends are always shown (decided 13d). `null`: Meta gave none.
export function formatRange(range) {
  if (range === null || range === undefined) {
    return "—";
  }
  const [lower, upper] = range;
  if (upper === null) {
    return `${formatCompact(lower)} ou mais`; // Meta's open top band of impressions
  }
  return lower === upper ? formatCompact(lower) : `${formatCompact(lower)} a ${formatCompact(upper)}`;
}

export function formatReaisRange(range) {
  return range === null || range === undefined ? "—" : `R$ ${formatRange(range)}`;
}

// "2026-09-12" or "2026-09-12T18:55:36Z" → "12/09/2026".
export function formatDay(dayOrMoment) {
  const [year, month, day] = dayOrMoment.slice(0, 10).split("-");
  return `${day}/${month}/${year}`;
}

const MILLISECONDS_PER_DAY = 86_400_000;

export function dayNumber(day) {
  return Math.round(Date.parse(`${day}T00:00:00Z`) / MILLISECONDS_PER_DAY);
}

export function dayFromNumber(number) {
  return new Date(number * MILLISECONDS_PER_DAY).toISOString().slice(0, 10);
}

// Every day from `firstDay` to `lastDay`, both included.
export function dayRange(firstDay, lastDay) {
  const days = [];
  for (let number = dayNumber(firstDay); number <= dayNumber(lastDay); number += 1) {
    days.push(dayFromNumber(number));
  }
  return days;
}
