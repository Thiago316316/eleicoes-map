// The parties' own colours (17/12/2026): each candidate is painted in their party's colour, on the office map,
// the candidate's map, the comparison and the charts.
//
// Source: English Wikipedia's party colour data, Module:Political_party (one page per first letter of the
// party's article, e.g. https://en.wikipedia.org/wiki/Module:Political_party/P), read on 17/12/2026. The TSE
// publishes no colours. A party missing here gets a neutral grey.
//
// Two changes, so the colour can be seen and told apart (the dataviz rules), both kept as close to the
// party's own as possible:
// - lifted and toned: on the dark page a party colour keeps its hue but gets a lightness between 0.62 and 0.80
//   (OKLab), so a black or navy colour doesn't vanish into the background, and a chroma of at most 0.15, so a
//   pure red (PT, PSOL) doesn't glare;
// - swapped: when two colours shown together are too close (ΔE under 15, OKLab × 100, the floor for readers
//   with normal colour vision), the second gets the first free colour of the page's palette, and says so.
//
// What this file does, function by function:
// 1. distinctPartyColours: the colours of the parties shown together, in order, swapped when too close.
//    - partyColour: a party's own colour, lifted.
//      - liftedColour: the lightness moved into the band and the chroma capped, the hue kept.
//    - firstFreeColour: the first colour of the palette far enough from every one taken.
//    - colourDistance: ΔE between two colours (OKLab × 100).
// 2. shareRamp: 5 steps of a colour's hue, dark to light (the candidate's map).
// 3. textColour: the light step of a colour, for text on the panels.
//    textOnColour: black or white, whichever reads better on a colour (a pressed button).
// 4. OKLab conversions: hexToOklab / oklabToHex (with fitIntoGamut: less chroma until it is a real colour)
//    / linearToSrgb / srgbToLinear.

const WIKIPEDIA_PARTY_COLOURS = {
  AGIR: "#025B97",
  AVANTE: "#088F8F",
  CIDADANIA: "#EC008C",
  DC: "#015F9D",
  DEMOCRATA: "#003366",
  MDB: "#30914D",
  MISSÃO: "#FDBF35",
  MOBILIZA: "#EC2300",
  NOVO: "#F3701B",
  PCB: "#FF0000",
  PCDOB: "#820000",
  PCO: "#BB0000",
  PDT: "#C21E56",
  PL: "#015AAA",
  PODE: "#2DA933",
  PP: "#203F71",
  PRD: "#008000",
  PRTB: "#2CB53F",
  PSB: "#FFCC00",
  PSD: "#FFA500",
  PSDB: "#0F2BC5",
  PSOL: "#E2202A",
  PSTU: "#C4122D",
  PT: "#E20E28",
  PV: "#006600",
  REDE: "#379E8D",
  REPUBLICANOS: "#0070C5",
  SOLIDARIEDADE: "#FF9C2B",
  UNIÃO: "#2FBEF2",
  UP: "#000000",
};
const UNKNOWN_PARTY_COLOUR = "#8d8e88";
// When a party's colour is too close to one already shown: the page's palette for dark backgrounds.
const SWAP_PALETTE = ["#338ced", "#e76624", "#00a888", "#d66fc0", "#e69f00", "#b6d5f8"];
const LIGHTNESS_BAND = [0.62, 0.8];
const LARGEST_CHROMA = 0.15;
const SMALLEST_DISTANCE = 15;
const RAMP_STEPS = [
  { lightness: 0.3, chroma: 0.6 },
  { lightness: 0.42, chroma: 0.8 },
  { lightness: 0.56, chroma: 1 },
  { lightness: 0.72, chroma: 0.8 },
  { lightness: 0.88, chroma: 0.45 },
];
const TEXT_LIGHTNESS = 0.82;

// `parties`: abbreviations, most important first; `taken`: colours already on screen (the "others" grey).
// Returns [{ party, colour, own, closeTo }]: `own` false when swapped, `closeTo` the party it was too close to.
// Two passes: first every party that can keep its own colour keeps it, then the others get palette colours
// far from all of those (so a swapped colour never pushes out a later party's own).
export function distinctPartyColours(parties, taken = []) {
  const kept = [];
  const chosen = parties.map((party) => {
    const colour = partyColour(party);
    const clash = kept.find((other) => colourDistance(other.colour, colour) < SMALLEST_DISTANCE);
    const clashesTaken = taken.some((other) => colourDistance(other, colour) < SMALLEST_DISTANCE);
    const entry = { party, colour, own: clash === undefined && !clashesTaken, closeTo: clash?.party ?? null };
    if (entry.own) {
      kept.push(entry);
    }
    return entry;
  });
  const used = [...taken, ...kept.map((entry) => entry.colour)];
  for (const entry of chosen.filter((candidate) => !candidate.own)) {
    entry.colour = firstFreeColour(used);
    used.push(entry.colour);
  }
  return chosen;
}

export function partyColour(party) {
  const own = Object.hasOwn(WIKIPEDIA_PARTY_COLOURS, party) ? WIKIPEDIA_PARTY_COLOURS[party] : UNKNOWN_PARTY_COLOUR;
  return liftedColour(own);
}

function liftedColour(hex) {
  const [lightness, greenRed, blueYellow] = hexToOklab(hex);
  const lifted = Math.min(Math.max(lightness, LIGHTNESS_BAND[0]), LIGHTNESS_BAND[1]);
  const chroma = Math.hypot(greenRed, blueYellow);
  const toned = chroma > LARGEST_CHROMA ? LARGEST_CHROMA / chroma : 1;
  return oklabToHex([lifted, greenRed * toned, blueYellow * toned]);
}

function firstFreeColour(used) {
  const free = SWAP_PALETTE.find((colour) => used.every((other) => colourDistance(other, colour) >= SMALLEST_DISTANCE));
  return free ?? UNKNOWN_PARTY_COLOUR;
}

export function colourDistance(firstHex, secondHex) {
  const first = hexToOklab(firstHex);
  const second = hexToOklab(secondHex);
  return 100 * Math.hypot(first[0] - second[0], first[1] - second[1], first[2] - second[2]);
}

// The candidate's map: dark (little) to light (much), all in the colour's hue.
export function shareRamp(hex) {
  const [, greenRed, blueYellow] = hexToOklab(hex);
  return RAMP_STEPS.map((step) => oklabToHex([step.lightness, greenRed * step.chroma, blueYellow * step.chroma]));
}

export function textColour(hex) {
  const [, greenRed, blueYellow] = hexToOklab(hex);
  return oklabToHex([TEXT_LIGHTNESS, greenRed * 0.6, blueYellow * 0.6]);
}

// WCAG contrast of white and of near black on the colour; the larger wins.
export function textOnColour(hex) {
  const [red, green, blue] = [1, 3, 5].map((start) => srgbToLinear(parseInt(hex.slice(start, start + 2), 16) / 255));
  const luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
  const darkLuminance = 0.006;
  return 1.05 / (luminance + 0.05) >= (luminance + 0.05) / (darkLuminance + 0.05) ? "#ffffff" : "#111214";
}

function hexToOklab(hex) {
  const [red, green, blue] = [1, 3, 5].map((start) => srgbToLinear(parseInt(hex.slice(start, start + 2), 16) / 255));
  const long = Math.cbrt(0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue);
  const medium = Math.cbrt(0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue);
  const short = Math.cbrt(0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue);
  return [
    0.2104542553 * long + 0.793617785 * medium - 0.0040720468 * short,
    1.9779984951 * long - 2.428592205 * medium + 0.4505937099 * short,
    0.0259040371 * long + 0.7827717662 * medium - 0.808675766 * short,
  ];
}

function oklabToHex(oklab) {
  const channels = fitIntoGamut(oklab);
  return `#${channels.map((channel) => Math.round(linearToSrgb(channel) * 255).toString(16).padStart(2, "0")).join("")}`;
}

// Halves the chroma step by step (bisection) until the colour fits in sRGB; returns its linear channels.
function fitIntoGamut([lightness, greenRed, blueYellow]) {
  const linearOf = (scale) => {
    const long = (lightness + 0.3963377774 * greenRed * scale + 0.2158037573 * blueYellow * scale) ** 3;
    const medium = (lightness - 0.1055613458 * greenRed * scale - 0.0638541728 * blueYellow * scale) ** 3;
    const short = (lightness - 0.0894841775 * greenRed * scale - 1.291485548 * blueYellow * scale) ** 3;
    return [
      4.0767416621 * long - 3.3077115913 * medium + 0.2309699292 * short,
      -1.2684380046 * long + 2.6097574011 * medium - 0.3413193965 * short,
      -0.0041960863 * long - 0.7034186147 * medium + 1.707614701 * short,
    ];
  };
  const fits = (channels) => channels.every((channel) => channel >= -0.0001 && channel <= 1.0001);
  let [low, high] = [0, 1];
  if (fits(linearOf(1))) {
    return linearOf(1).map((channel) => Math.min(Math.max(channel, 0), 1));
  }
  for (let step = 0; step < 20; step += 1) {
    const middle = (low + high) / 2;
    [low, high] = fits(linearOf(middle)) ? [middle, high] : [low, middle];
  }
  return linearOf(low).map((channel) => Math.min(Math.max(channel, 0), 1));
}

function linearToSrgb(channel) {
  return channel <= 0.0031308 ? 12.92 * channel : 1.055 * channel ** (1 / 2.4) - 0.055;
}

function srgbToLinear(channel) {
  return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
}
