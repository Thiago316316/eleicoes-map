// The search box (step 13d): finds a candidate of `search.json` by ballot name or name, as typed.
//
// What this file does, function by function:
// 1. createSearchBox: wires the input and its list; calls `onChoose(candidate)` on a pick.
//    1. showMatches: the list for what is typed.
//       - matchingCandidates: every candidate whose words start with each typed word, best first.
//         - compareMatches: exact ballot name first, then the elected, then by office, then by name.
//       - resultButton: one line of the list.
// 2. foldName: what is typed, folded like `search_key` (site_data.md §3: tables::name_text::normalize,
//    then lowercase). Must stay the same as the Rust function.
//    - foldLetter: an accented or Cyrillic capital → its plain Latin letter.

import { MAP_OFFICES, OFFICE_LABELS, RESULT_LABELS, labelOf } from "./labels.js";
import { textElement } from "./page_text.js";

const MAXIMUM_RESULTS = 12;
const MINIMUM_TYPED = 2;
const OFFICE_ORDER = MAP_OFFICES.map((entry) => entry.office);

export function createSearchBox({ input, list, candidates, onChoose }) {
  const searchable = candidates.map((candidate) => ({
    candidate,
    words: candidate.search_key.split(" "),
    ballotKey: foldName(candidate.ballot_name),
  }));
  const choose = (candidate) => {
    input.value = "";
    list.replaceChildren();
    onChoose(candidate);
  };
  input.addEventListener("input", () => showMatches(searchable, input.value, list, choose));
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && list.firstElementChild !== null) {
      list.firstElementChild.querySelector("button").click();
    }
    if (event.key === "Escape") {
      list.replaceChildren();
    }
  });
}

function showMatches(searchable, typed, list, choose) {
  const query = foldName(typed);
  if (query.length < MINIMUM_TYPED) {
    list.replaceChildren();
    return;
  }
  const found = matchingCandidates(searchable, query);
  const lines = found.slice(0, MAXIMUM_RESULTS).map((match) => {
    const line = document.createElement("li");
    line.append(resultButton(match.candidate, choose));
    return line;
  });
  if (lines.length === 0) {
    lines.push(textElement("li", "Nenhum candidato encontrado.", "search-empty"));
  }
  list.replaceChildren(...lines);
}

function matchingCandidates(searchable, query) {
  const typedWords = query.split(" ");
  const found = searchable.filter((entry) =>
    typedWords.every((typedWord) => entry.words.some((word) => word.startsWith(typedWord))),
  );
  return found.sort((first, second) => compareMatches(first, second, query));
}

function compareMatches(first, second, query) {
  const exact = Number(second.ballotKey === query) - Number(first.ballotKey === query);
  const elected = Number(second.candidate.result === "elected") - Number(first.candidate.result === "elected");
  const officeRank = (entry) => {
    const position = OFFICE_ORDER.indexOf(entry.candidate.office);
    return position === -1 ? OFFICE_ORDER.length : position;
  };
  return (
    exact ||
    elected ||
    officeRank(first) - officeRank(second) ||
    first.candidate.ballot_name.localeCompare(second.candidate.ballot_name, "pt-BR")
  );
}

function resultButton(candidate, choose) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "search-result";
  const details = [
    labelOf(OFFICE_LABELS, candidate.office),
    candidate.state_abbreviation,
    candidate.party_abbreviation,
  ];
  if (candidate.result !== null) {
    details.push(labelOf(RESULT_LABELS, candidate.result));
  }
  button.append(
    textElement("span", candidate.ballot_name, "search-name"),
    textElement("span", details.join(" · "), "search-details"),
  );
  button.addEventListener("click", () => choose(candidate));
  return button;
}

// The Rust `normalize`: uppercase, fold, drop accents written apart, every run of other characters → one
// space; then lowercase, as `search_key` is.
export function foldName(text) {
  let folded = "";
  let separatorPending = false;
  for (const character of text.toUpperCase()) {
    const letter = foldLetter(character);
    if (/[̀-ͯ]/u.test(letter)) {
      continue;
    }
    if (/^[A-Z0-9]$/u.test(letter)) {
      if (separatorPending && folded.length > 0) {
        folded += " ";
      }
      separatorPending = false;
      folded += letter;
    } else {
      separatorPending = true;
    }
  }
  return folded.toLowerCase();
}

const FOLDED_LETTERS = new Map([
  ..."ÁÀÂÃÄ".split("").map((letter) => [letter, "A"]),
  ["Ç", "C"],
  ..."ÉÈÊË".split("").map((letter) => [letter, "E"]),
  ..."ÍÌÎÏ".split("").map((letter) => [letter, "I"]),
  ["Ñ", "N"],
  ..."ÓÒÔÕÖ".split("").map((letter) => [letter, "O"]),
  ..."ÚÙÛÜ".split("").map((letter) => [letter, "U"]),
  ["Ý", "Y"],
  // Cyrillic capitals drawn like a Latin one: А В Е Ѕ І Ј К М Н О Р С Т Х У.
  ...[..."АВЕЅІЈКМНОРСТХУ"].map((letter, position) => [letter, "ABESIJKMHOPCTXY"[position]]),
]);

function foldLetter(character) {
  return FOLDED_LETTERS.get(character) ?? character;
}
