// "Fontes e links" (UI round 7): a window, opened from the top bar, with where every number comes from (links
// to the public sources) and the data as CSV files (downloads.js).
//
// The links are fixed addresses written here, never taken from the data (security #12.7): the TSE's and the
// IBGE's open data, Meta's Ad Library, and the study behind the estimates. Each opens in a new tab, with no
// referrer and a visible warning that it leaves the site.
//
// What this file does, function by function:
// 1. openSourcesPanel: fills the window for what is on screen now, then opens it.
//    - sourcesSection: the sources, a block each.
//      - sourceBlock: one source: what we took, the links.
//    - downloadsSection: the download buttons: the office map, each candidate on screen, every candidate, the
//      themes.
//      - candidateDownloads: one candidate's three files.
//      - downloadButton: one button; the data is read when it is pressed.
//      - municipalityNames: municipalities.json, read once.

import { externalLink, fetchSiteFile, formatDay, linkWarning, textElement } from "./page_text.js";
import {
  candidateItemsTable,
  candidateListTable,
  candidateSummaryTable,
  candidateVotesTable,
  downloadCsv,
  fileSlug,
  officeMapTable,
  themeTermsTable,
} from "./downloads.js";

const TSE_FILES = "https://cdn.tse.jus.br/estatistica/sead/odsele/";

// Every link of the window; `warning` says where it goes.
const SOURCES = [
  {
    title: "TSE (Tribunal Superior Eleitoral): dados abertos",
    used: "Candidatos, votos por município e zona, resultado, redes sociais declaradas, gastos de impulsionamento declarados na prestação de contas e perfil do eleitorado.",
    warning: "Abre o site do TSE. Os arquivos ZIP são grandes.",
    links: [
      ["Portal de dados abertos do TSE", "https://dadosabertos.tse.jus.br/"],
      ["Candidatos 2026 (ZIP)", `${TSE_FILES}consulta_cand/consulta_cand_2026.zip`],
      ["Redes sociais dos candidatos 2026 (ZIP)", `${TSE_FILES}consulta_cand/rede_social_candidato_2026.zip`],
      ["Votação por município e zona 2026 (ZIP)", `${TSE_FILES}votacao_candidato_munzona/votacao_candidato_munzona_2026.zip`],
      ["Prestação de contas dos candidatos 2026 (ZIP)", `${TSE_FILES}prestacao_contas/prestacao_de_contas_eleitorais_candidatos_2026.zip`],
      ["Perfil do eleitorado 2026 (ZIP)", `${TSE_FILES}perfil_eleitorado/perfil_eleitorado_2026.zip`],
      ["Códigos de município TSE e IBGE (ZIP)", `${TSE_FILES}municipio_tse_ibge/municipio_tse_ibge.zip`],
    ],
  },
  {
    title: "IBGE: Censo 2022 e malha municipal",
    used: "Religião, área urbana, alfabetização e renda de cada município (Censo 2022, tabelas do SIDRA) e os contornos dos municípios no mapa (malha 2025).",
    warning: "Abre o site do IBGE.",
    links: [
      ["Religião (tabela 10198)", "https://sidra.ibge.gov.br/tabela/10198"],
      ["Situação do domicílio, urbana ou rural (tabela 9923)", "https://sidra.ibge.gov.br/tabela/9923"],
      ["Alfabetização (tabela 9543)", "https://sidra.ibge.gov.br/tabela/9543"],
      ["Renda por pessoa (tabela 10295)", "https://sidra.ibge.gov.br/tabela/10295"],
      ["Malha municipal 2025 (ZIP)", "https://geoftp.ibge.gov.br/organizacao_do_territorio/malhas_territoriais/malhas_municipais/municipio_2025/Brasil/BR_Municipios_2025.zip"],
    ],
  },
  {
    title: "Meta: Biblioteca de Anúncios e Instagram",
    used: "Os anúncios (gasto, exibições, público, estados, textos), pela API da Biblioteca de Anúncios; os posts e seguidores das contas de Instagram declaradas ao TSE, pela API do Instagram.",
    warning: "Abre um site da Meta.",
    links: [
      ["Biblioteca de Anúncios", "https://www.facebook.com/ads/library/"],
      ["API da Biblioteca de Anúncios", "https://www.facebook.com/ads/library/api/"],
      ["API do Instagram (documentação)", "https://developers.facebook.com/docs/instagram-platform/"],
    ],
  },
  {
    title: "Estudo usado nas estimativas por dia",
    used: "Thorgren, Mohammadinodooshan e Carlsson, \"Temporal Dynamics of User Engagement on Instagram\", WebSci 2024: a curva de crescimento das visualizações, curtidas e comentários.",
    warning: "Abre o PDF do estudo, no site da Universidade de Linköping.",
    links: [["O estudo (PDF, em inglês)", "https://www.ida.liu.se/~nikca89/papers/websci24.pdf"]],
  },
];

let namesRead = null;

// `state`: { office (a MAP_OFFICES entry), roundNumber, candidates: [file, ...] on screen, candidateList: search.json's entries,
// candidatesById, themes, dataDates }.
export function openSourcesPanel(dialog, state) {
  const close = textElement("button", "Fechar", "sources-close");
  close.type = "button";
  close.addEventListener("click", () => dialog.close());
  const heading = document.createElement("div");
  heading.className = "sources-heading";
  heading.append(textElement("h2", "Fontes e links"), close);
  dialog.replaceChildren(heading, downloadsSection(state), sourcesSection(state.dataDates));
  dialog.showModal();
}

function sourcesSection(dataDates) {
  const section = document.createElement("section");
  const dates = [
    ["votos do TSE", dataDates.tse],
    ["anúncios da Meta", dataDates.meta_ads],
    ["Instagram", dataDates.instagram],
  ].filter(([, day]) => day !== null).map(([label, day]) => `${label} até ${formatDay(day)}`);
  section.append(
    textElement("h3", "De onde vêm os dados"),
    textElement("p", `Dados: ${dates.join(" · ")}. Todos são públicos.`, "card-note"),
    ...SOURCES.map(sourceBlock),
  );
  return section;
}

function sourceBlock(source) {
  const block = document.createElement("div");
  block.className = "source-block";
  const warning = linkWarning(`⚠ ${source.warning} Os links abrem em uma nova aba, fora deste site.`);
  block.append(textElement("p", source.title, "source-title"), textElement("p", source.used, "source-used"), warning);
  for (const [label, address] of source.links) {
    block.append(externalLink(address, label, source.warning, warning));
  }
  return block;
}

function downloadsSection(state) {
  const section = document.createElement("section");
  const office = state.office;
  const mapName = `${office.label}, ${state.roundNumber}º turno`;
  const mapPath = `maps/${office.office}_round_${state.roundNumber}.json`;
  const buttons = document.createElement("div");
  buttons.className = "download-buttons";
  buttons.append(
    downloadButton(`Mapa: ${mapName}`, `mapa_${office.office}_turno_${state.roundNumber}.csv`, async () =>
      officeMapTable(await fetchSiteFile(mapPath), await municipalityNames(), state.candidatesById),
    ),
    ...state.candidates.flatMap((file) => candidateDownloads(file, state)),
    downloadButton("Lista de todos os candidatos", "candidatos_2026.csv", async () => candidateListTable(state.candidateList)),
    downloadButton("Temas e termos procurados nos textos", "temas_e_termos.csv", async () => themeTermsTable(state.themes)),
  );
  section.append(
    textElement("h3", "Baixar os dados (CSV)"),
    textElement("p", "Separados por ponto e vírgula, decimais com vírgula: abrem direto no Excel ou no LibreOffice em português. São os mesmos dados que o site mostra.", "card-note"),
    buttons,
  );
  return section;
}

function candidateDownloads(file, state) {
  const name = file.card.ballot_name;
  const slug = `${fileSlug(name)}_${file.candidate_id}`;
  return [
    downloadButton(`${name}: votos por município`, `${slug}_votos_por_municipio.csv`, async () =>
      candidateVotesTable(file, await municipalityNames()),
    ),
    downloadButton(`${name}: posts, anúncios e menções`, `${slug}_posts_anuncios_mencoes.csv`, async () =>
      candidateItemsTable(file, state.themes, state.candidatesById),
    ),
    downloadButton(`${name}: resumo (votos, gastos, público, contas)`, `${slug}_resumo.csv`, async () =>
      candidateSummaryTable(file, state.themes),
    ),
  ];
}

// `makeTable`: async, returns { header, rows }; run only when the button is pressed.
function downloadButton(label, fileName, makeTable) {
  const button = textElement("button", `⤓ ${label}`, "download-button");
  button.type = "button";
  button.addEventListener("click", async () => {
    button.disabled = true;
    try {
      downloadCsv(fileName, await makeTable());
    } catch (error) {
      console.error(error);
      button.textContent = `Erro ao gerar: ${label}`;
    } finally {
      button.disabled = false;
    }
  });
  return button;
}

async function municipalityNames() {
  namesRead ??= fetchSiteFile("municipalities.json");
  return namesRead;
}
