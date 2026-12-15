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
// 6. Links out of the site (rule #12.7): isInstagramLink, isAdId, adLibraryLink check and build them;
//    externalLink makes one, with its warning (linkWarning, or one shared by several links).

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

const INSTAGRAM_LINK_START = "https://www.instagram.com/";
// The Ad Library page of one ad, built from its numeric id only (decided 14/12/2026, site_data.md §8 point 5).
const AD_LIBRARY_LINK_START = "https://www.facebook.com/ads/library/?id=";
const AD_ID_PATTERN = /^\d{1,25}$/u;
let linkWarningCount = 0;

export function isInstagramLink(address) {
  return typeof address === "string" && address.startsWith(INSTAGRAM_LINK_START);
}

export function isAdId(adId) {
  return typeof adId === "string" && AD_ID_PATTERN.test(adId);
}

// `adId`: checked with isAdId first.
export function adLibraryLink(adId) {
  return `${AD_LIBRARY_LINK_START}${adId}`;
}

// A link out of the site (rule #12.7): a new tab, no opener, no referrer, and a visible warning of where it
// goes, tied to the link for screen readers. `address` must be one of the allowed kinds (checked by callers).
// `sharedWarning`: a warning element already on screen for several links (it needs an id); none gives the link
// a warning of its own under it.
export function externalLink(address, label, warning, sharedWarning = null) {
  const block = document.createElement("p");
  block.className = "item-link-block";
  const link = textElement("a", `${label} ↗`, "item-link");
  link.href = address;
  link.rel = "noopener noreferrer";
  link.referrerPolicy = "no-referrer";
  link.target = "_blank";
  link.title = warning;
  block.append(link);
  let note = sharedWarning;
  if (note === null) {
    note = linkWarning(warning);
    block.append(note);
  }
  link.setAttribute("aria-describedby", note.id);
  return block;
}

// The visible warning of a link out of the site, with an id for aria-describedby.
export function linkWarning(warning) {
  const note = textElement("span", warning, "item-link-warning");
  linkWarningCount += 1;
  note.id = `link-warning-${linkWarningCount}`;
  return note;
}
