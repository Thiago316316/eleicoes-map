// The CSV downloads of "Fontes e links" (UI round 7). Each file is made in the browser from the site's own
// files (the same data the page shows, nothing more), then saved with a download link.
//
// The format is the one a Brazilian spreadsheet opens as it is: columns separated by ";", decimals with ",",
// UTF-8 with a byte order mark (so accents survive). A text cell starting with = + - @ gets a "'" in front, so a
// spreadsheet never runs it as a formula.
//
// What this file does, function by function:
// 1. downloadCsv: makes the file and saves it.
//    - csvText / csvCell: the rows as CSV, and one cell.
//    - fileSlug: a candidate's ballot name as part of a file name.
// 2. The tables, one per kind of file:
//    - officeMapTable: the office map (the most voted per municipality).
//    - candidateVotesTable: a candidate's votes per municipality and round.
//    - candidateItemsTable: a candidate's posts, ads and mentions, as listed on the timeline.
//      - itemRow: one item (only the links the page shows: Instagram posts, own ads' Ad Library pages).
//    - candidateSummaryTable: the cards' numbers (votes, regions, municipalities, census, spending, accounts).
//      - spendingRows: the spending part.
//    - candidateListTable: every candidate (search.json).
//    - themeTermsTable: the themes and the terms searched for them (themes.json).

import { FORMAT_LABELS, OFFICE_LABELS, PLATFORM_LABELS, RESULT_LABELS, VARIABLE_LABELS, audienceLabel, labelOf } from "./labels.js";
import { adLibraryLink, isAdId, isInstagramLink, ownValue } from "./page_text.js";

const BYTE_ORDER_MARK = "﻿";
const FORMULA_START = /^[=+\-@\t\r]/u;

// `table`: { header: [...], rows: [[...]] }.
export function downloadCsv(fileName, table) {
  const blob = new Blob([csvText(table)], { type: "text/csv;charset=utf-8" });
  const address = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = address;
  link.download = fileName;
  document.body.append(link);
  link.click();
  link.remove();
  setTimeout(() => URL.revokeObjectURL(address), 1000);
}

function csvText({ header, rows }) {
  const lines = [header, ...rows].map((row) => row.map(csvCell).join(";"));
  return `${BYTE_ORDER_MARK}${lines.join("\r\n")}\r\n`;
}

function csvCell(value) {
  if (value === null || value === undefined) {
    return "";
  }
  if (typeof value === "number") {
    return String(value).replace(".", ",");
  }
  let text = String(value);
  if (FORMULA_START.test(text)) {
    text = `'${text}`;
  }
  return /[;"\r\n]/u.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

// "FLAVIO BOLSONARO" → "flavio_bolsonaro".
export function fileSlug(ballotName) {
  return ballotName
    .normalize("NFD")
    .replace(/[̀-ͯ]/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/gu, "_")
    .replace(/^_|_$/gu, "");
}

// `names`: municipalities.json; `candidatesById`: search.json's entries by id.
export function officeMapTable(mapFile, names, candidatesById) {
  const rows = Object.entries(mapFile.municipalities).map(([code, municipality]) => {
    const [name, state] = ownValue(names.municipalities, code) ?? [null, null];
    const winner = candidatesById.get(municipality.most_voted);
    return [
      Number(code),
      name,
      state,
      mapFile.round_number,
      winner?.ballot_name ?? municipality.most_voted,
      winner?.party_abbreviation ?? null,
      municipality.most_voted_votes,
      municipality.valid_votes,
    ];
  });
  const header = ["codigo_ibge", "municipio", "uf", "turno", "mais_votado", "partido", "votos_do_mais_votado", "votos_validos"];
  return { header, rows };
}

export function candidateVotesTable(file, names) {
  const rows = Object.entries(file.votes_by_municipality).flatMap(([round, votes]) =>
    Object.entries(votes).map(([code, [candidateVotes, validVotes]]) => {
      const [name, state] = ownValue(names.municipalities, code) ?? [null, null];
      const share = validVotes > 0 ? Number((candidateVotes / validVotes).toFixed(6)) : null;
      return [Number(code), name, state, Number(round), candidateVotes, validVotes, share];
    }),
  );
  return { header: ["codigo_ibge", "municipio", "uf", "turno", "votos", "votos_validos", "parte_dos_validos"], rows };
}

export function candidateItemsTable(file, themes, candidatesById) {
  const header = [
    "tipo", "inicio", "fim", "formato", "plataformas", "gasto_min_reais", "gasto_max_reais", "impressoes_min",
    "impressoes_max", "visualizacoes", "curtidas", "comentarios", "temas", "anunciado_por", "link", "texto",
  ];
  return { header, rows: file.items.filter((item) => ["post", "ad", "mention"].includes(item.kind)).map((item) => itemRow(file, item, { themes, candidatesById })) };
}

function itemRow(file, item, { themes, candidatesById }) {
  const kind = { post: "post", ad: "anúncio próprio", mention: "menção em anúncio de outro" }[item.kind];
  const themeLabels = (item.themes ?? []).map((key) => ownValue(themes.themes, key)?.label ?? key).join(", ");
  const text = item.text === null || item.text === undefined ? null : file.texts[item.text];
  const isPost = item.kind === "post";
  let link = null;
  if (isPost && isInstagramLink(item.permalink)) {
    link = item.permalink;
  } else if (item.kind === "ad" && isAdId(item.ad_id)) {
    link = adLibraryLink(item.ad_id);
  }
  // A mention's page is named only when it is a candidate's (security #11).
  const by = item.kind === "mention" ? (candidatesById.get(item.by_candidate_id)?.ballot_name ?? null) : null;
  return [
    kind,
    isPost ? item.uploaded_at : item.delivery_start,
    isPost ? null : item.delivery_stop,
    isPost ? labelOf(FORMAT_LABELS, item.format) : null,
    (item.platforms ?? []).map((platform) => labelOf(PLATFORM_LABELS, platform)).join(", "),
    item.spend_reais?.[0] ?? null,
    item.spend_reais?.[1] ?? null,
    item.impressions?.[0] ?? null,
    item.impressions?.[1] ?? null,
    isPost ? item.views : null,
    isPost ? item.likes : null,
    isPost ? item.comments : null,
    themeLabels,
    by,
    link,
    text,
  ];
}

export function candidateSummaryTable(file, themes) {
  const rows = file.card.rounds.map((round) => ["votos", `${round.round_number}º turno`, round.votes, round.valid_votes_share]);
  const demography = file.demography;
  if (demography !== null) {
    for (const [region, votes] of Object.entries(demography.votes_by_major_region)) {
      rows.push(["votos por região", region, votes, null]);
    }
    for (const place of demography.top_municipalities) {
      const name = place.municipality_name === null ? String(place.ibge_municipality_code) : `${place.municipality_name} (${place.state_abbreviation})`;
      rows.push(["municípios com mais votos", name, place.votes, place.share]);
    }
    for (const relation of demography.census_relations) {
      rows.push(["correlação com o censo (r)", labelOf(VARIABLE_LABELS, relation.variable), relation.correlation, null]);
    }
  }
  rows.push(...spendingRows(file.spending, themes));
  for (const account of file.accounts) {
    const followers = account.visible ? account.followers_count : null;
    rows.push([`seguidores no Instagram em ${account.fetched_date}`, `@${account.username}`, followers, null]);
  }
  return { header: ["secao", "item", "valor_ou_minimo", "maximo_ou_parte"], rows };
}

function spendingRows(spending, themes) {
  if (spending === null) {
    return [];
  }
  const rows = [];
  if (spending.meta_reais !== null) {
    rows.push(["gasto na Meta (reais)", "total", ...spending.meta_reais]);
  }
  if (spending.tse_boosting_cents !== null) {
    rows.push(["impulsionamento declarado ao TSE (reais)", "total", spending.tse_boosting_cents / 100, null]);
  }
  for (const [theme, range] of Object.entries(spending.meta_reais_by_theme)) {
    rows.push(["gasto na Meta por tema (reais)", ownValue(themes.themes, theme)?.label ?? theme, ...range]);
  }
  for (const [state, range] of Object.entries(spending.meta_reais_by_state)) {
    rows.push(["gasto na Meta por estado (reais)", state, ...range]);
  }
  for (const [group, range] of Object.entries(spending.meta_audience ?? {})) {
    rows.push(["quem viu os anúncios (parte)", audienceLabel(group), ...range]);
  }
  return rows;
}

export function candidateListTable(candidates) {
  const rows = candidates.map((candidate) => [
    candidate.candidate_id,
    candidate.ballot_name,
    candidate.name,
    labelOf(OFFICE_LABELS, candidate.office),
    candidate.state_abbreviation,
    candidate.party_abbreviation,
    candidate.result === null ? null : labelOf(RESULT_LABELS, candidate.result),
  ]);
  return { header: ["id_candidato", "nome_de_urna", "nome", "cargo", "uf", "partido", "resultado"], rows };
}

export function themeTermsTable(themes) {
  const rows = themes.terms
    .filter((term) => term.bubble !== "ignored")
    .map((term) => [term.term, term.themes.map((key) => ownValue(themes.themes, key)?.label ?? key).join(", ")]);
  return { header: ["termo", "temas"], rows };
}
