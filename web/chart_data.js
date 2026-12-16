// The graph view's numbers (step 13e), computed in the browser from one candidate file (site_data.md §5) and
// themes.json (§7). Posts are the candidate's own Instagram posts; the network also counts their own ads. Mentions
// (other people's ads) are never counted. Nothing here touches the page.
//
// What this file does, function by function:
// 0. postsOf / termLabel / themeLabel: the posts of a file; a term's and a theme's name (themes.json).
// 1. termEngagement: per term found in the posts: posts, engagement summed, median per post; most engaged first.
//    - postEngagement: one post's likes plus comments (likes hidden: comments only).
//    - median: the middle value of a list of numbers.
// 2. themeShares: per theme: the share of the posts that have it.
// 3. themesByWeek: posts per week for the themes found in most posts (weeks start on Monday, UTC).
//    - weekStart: the Monday of a day.
// 4. formatSummary: per format: posts and median engagement.
// 5. termNetwork: the terms found in most posts and own ads, and how often two of them are found together.
//    - termCounts / pairCounts: the counting steps.

import { dayFromNumber, dayNumber, ownValue } from "./page_text.js";

export const TOP_TERMS = 15;
export const TOP_LINE_THEMES = 5;
const NETWORK_TERMS = 20;
const NETWORK_PAIRS = 40;
const DAYS_PER_WEEK = 7;

export function postsOf(file) {
  return file.items.filter((item) => item.kind === "post");
}

export function termLabel(themes, position) {
  return themes.terms[position]?.term ?? "?";
}

export function themeLabel(themes, key) {
  return ownValue(themes.themes, key)?.label ?? key;
}

// [{ term, posts, engagement, median }], the TOP_TERMS with most engagement.
export function termEngagement(file, themes) {
  const byTerm = new Map();
  for (const post of postsOf(file)) {
    const engagement = postEngagement(post);
    for (const position of post.terms) {
      byTerm.set(position, [...(byTerm.get(position) ?? []), engagement]);
    }
  }
  const rows = [...byTerm].map(([position, values]) => ({
    term: termLabel(themes, position),
    posts: values.length,
    engagement: values.reduce((sum, value) => sum + value, 0),
    median: median(values),
  }));
  return rows.sort((first, second) => second.engagement - first.engagement).slice(0, TOP_TERMS);
}

function postEngagement(post) {
  return (post.likes ?? 0) + (post.comments ?? 0);
}

function median(values) {
  if (values.length === 0) {
    return 0;
  }
  const sorted = [...values].sort((first, second) => first - second);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

// Map theme key → share of the posts (0 to 1); `posts` is how many posts there are.
export function themeShares(file) {
  const posts = postsOf(file);
  const counts = new Map();
  for (const post of posts) {
    for (const key of post.themes) {
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
  }
  const shares = new Map([...counts].map(([key, count]) => [key, count / posts.length]));
  return { posts: posts.length, shares };
}

// { weeks: ["2026-01-05", ...], lines: [{ key, label, counts: [per week] }] }, the TOP_LINE_THEMES themes.
export function themesByWeek(file, themes) {
  const firstWeek = dayNumber(weekStart(file.timeline_start));
  const lastWeek = dayNumber(weekStart(file.timeline_end));
  const weeks = [];
  for (let day = firstWeek; day <= lastWeek; day += DAYS_PER_WEEK) {
    weeks.push(dayFromNumber(day));
  }
  const { shares } = themeShares(file);
  const keys = [...shares].sort((first, second) => second[1] - first[1]).slice(0, TOP_LINE_THEMES);
  const lines = keys.map(([key]) => ({ key, label: themeLabel(themes, key), counts: weeks.map(() => 0) }));
  for (const post of postsOf(file)) {
    const week = (dayNumber(weekStart(post.uploaded_at.slice(0, 10))) - firstWeek) / DAYS_PER_WEEK;
    for (const line of lines.filter((entry) => post.themes.includes(entry.key))) {
      line.counts[week] = (line.counts[week] ?? 0) + 1;
    }
  }
  return { weeks, lines };
}

function weekStart(day) {
  const number = dayNumber(day);
  const weekday = (new Date(`${day}T00:00:00Z`).getUTCDay() + 6) % DAYS_PER_WEEK;
  return dayFromNumber(number - weekday);
}

// [{ format, posts, median }] in a fixed order (reel, image, carousel, then any other).
export function formatSummary(file) {
  const byFormat = new Map([["reel", []], ["image", []], ["carousel", []]]);
  for (const post of postsOf(file)) {
    byFormat.set(post.format, [...(byFormat.get(post.format) ?? []), postEngagement(post)]);
  }
  return [...byFormat]
    .filter(([, values]) => values.length > 0)
    .map(([format, values]) => ({ format, posts: values.length, median: median(values) }));
}

// { nodes: [{ term, items }], links: [{ source, target, items }] } (source and target are terms).
export function termNetwork(file, themes) {
  const own = file.items.filter((item) => item.kind === "post" || item.kind === "ad");
  const top = [...termCounts(own)].sort((first, second) => second[1] - first[1]).slice(0, NETWORK_TERMS);
  const chosen = new Set(top.map(([position]) => position));
  const pairs = [...pairCounts(own, chosen)].sort((first, second) => second[1] - first[1]).slice(0, NETWORK_PAIRS);
  return {
    nodes: top.map(([position, items]) => ({ term: termLabel(themes, position), items })),
    links: pairs.map(([pair, items]) => {
      const [source, target] = pair.split("-").map((position) => termLabel(themes, Number(position)));
      return { source, target, items };
    }),
  };
}

function termCounts(items) {
  const counts = new Map();
  for (const item of items) {
    for (const position of new Set(item.terms)) {
      counts.set(position, (counts.get(position) ?? 0) + 1);
    }
  }
  return counts;
}

// "first-second" (positions, smaller first) → items having both; only pairs found in 2 items or more.
function pairCounts(items, chosen) {
  const counts = new Map();
  for (const item of items) {
    const found = [...new Set(item.terms)].filter((position) => chosen.has(position)).sort((first, second) => first - second);
    for (let first = 0; first < found.length; first += 1) {
      for (let second = first + 1; second < found.length; second += 1) {
        const key = `${found[first]}-${found[second]}`;
        counts.set(key, (counts.get(key) ?? 0) + 1);
      }
    }
  }
  return new Map([...counts].filter(([, count]) => count >= 2));
}
