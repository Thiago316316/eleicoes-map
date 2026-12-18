// "How was this computed?" (UI round 6): a small "?" button after each label opens a short explanation of where
// the number comes from and how it was put together. The texts follow docs/site_data.md and docs/ENGINE_MODEL.md.
//
// What this file does, function by function:
// 1. explanationButton: the "?" button of one explanation.
//    - openExplanation: shows the explanation in one shared box next to the button (inside the open window, if
//      the button is in one).
//      - explanationBox: the box, made once (title, text, close button).
//      - placeBox: puts the box under the button, inside the window.
//    - closeExplanation: hides the box and gives the focus back to its button (Escape, a click elsewhere, a
//      scroll, the close button).
// 2. withExplanation: appends a label's button to an element and returns the element.

import { textElement } from "./page_text.js";

const BOX_MARGIN = 8;

// key → { title, text }; the text is plain, written by us, put in with textContent.
export const EXPLANATIONS = {
  result: {
    title: "Resultado",
    text: "Vem do resultado oficial do TSE (eleito ou não eleito). Vices e suplentes não têm resultado próprio: os votos são do titular da chapa.",
  },
  round_votes: {
    title: "Votos no turno",
    text: "Votos válidos dados ao candidato, somados em todas as zonas eleitorais, do arquivo de votação do TSE. A porcentagem é a parte dos votos válidos para o cargo no estado (no Brasil todo, para presidente). Brancos e nulos não entram.",
  },
  valid_share: {
    title: "Parte dos votos válidos",
    text: "Votos do candidato divididos pelos votos válidos para o cargo no estado (no Brasil todo, para presidente). Brancos e nulos não entram.",
  },
  by_region: {
    title: "Por região",
    text: "Votos do último turno em que o candidato teve votos, somados por grande região do IBGE. Votos dados no exterior ficam de fora.",
  },
  top_municipalities: {
    title: "Municípios com mais votos",
    text: "Os municípios onde o candidato teve mais votos (TSE). Entre parênteses, a parte dos votos válidos daquele município que foi para ele.",
  },
  census_relations: {
    title: "Onde foi melhor",
    text: "Comparamos, município a município, a parte dos votos do candidato com dados do Censo do IBGE (religião, renda, alfabetização, área urbana) e do perfil do eleitorado do TSE (idade, sexo, escolaridade). O r é a correlação, de −1 a 1; municípios com mais eleitores pesam mais. Mostramos as 5 mais fortes. Fala de lugares, não de pessoas: não diz em quem cada grupo votou. Não aparece quando a disputa tem menos de 30 municípios.",
  },
  meta_spend: {
    title: "Anúncios na Meta",
    text: "Soma do gasto dos anúncios do próprio candidato na Biblioteca de Anúncios da Meta (Facebook e Instagram). A Meta só informa uma faixa por anúncio (por exemplo, R$ 100 a R$ 199), então somamos os mínimos e os máximos. Um anúncio é do candidato quando o \"pago por\" traz o CNPJ ou o nome da campanha, ou quando sai da página do próprio candidato. Anúncios em outra moeda usam a estimativa em reais da Meta.",
  },
  tse_boosting: {
    title: "Impulsionamento declarado ao TSE",
    text: "Despesas de impulsionamento de conteúdo contratadas e declaradas pela campanha ao TSE. É um valor exato, mas vale para todas as plataformas (não só a Meta) e depende do que a campanha declarou.",
  },
  spend_by_theme: {
    title: "Gasto por tema",
    text: "Procuramos no texto de cada anúncio as palavras e expressões da lista pública de temas. A faixa de gasto do anúncio entra em cada tema encontrado: um anúncio com dois temas conta nos dois, por isso a soma dos temas passa do total. Mostramos os 5 maiores.",
  },
  spend_by_state: {
    title: "Gasto por estado",
    text: "A Meta informa em que proporção cada anúncio foi exibido em cada estado. Multiplicamos a faixa de gasto do anúncio por essa proporção e somamos. Mostramos os 5 maiores.",
  },
  audience: {
    title: "Quem viu os anúncios",
    text: "A Meta informa, por anúncio, a parte das exibições para cada sexo e faixa de idade. Juntamos os anúncios do candidato dando mais peso aos mais vistos. Como a Meta só dá faixas de exibições, fazemos a conta duas vezes (com o mínimo e com o máximo de cada anúncio) e mostramos os dois resultados. Mostramos os 5 grupos maiores.",
  },
  accounts: {
    title: "Contas no Instagram",
    text: "Os perfis de Instagram que o candidato declarou ao TSE e que coletamos. Os seguidores são os do dia da coleta. Uma conta compartilhada (como a de um partido, declarada por mais de um candidato) não tem os posts contados para ninguém.",
  },
  followers: {
    title: "Seguidores no Instagram",
    text: "Soma dos seguidores das contas de Instagram do próprio candidato, no dia da coleta. Contas compartilhadas com outro candidato e contas não públicas ficam de fora.",
  },
  timeline_posts: {
    title: "Posts na linha do tempo",
    text: "Posts das contas de Instagram do próprio candidato entre o começo e o fim da linha do tempo, na última coleta de cada conta.",
  },
  own_ads: {
    title: "Anúncios próprios",
    text: "Anúncios do próprio candidato na Biblioteca de Anúncios da Meta dentro da linha do tempo (veja \"Anúncios na Meta\" para como um anúncio é ligado ao candidato).",
  },
  mentions: {
    title: "Menções em anúncios de outros",
    text: "Anúncios encontrados ao buscar o nome do candidato na Biblioteca de Anúncios da Meta e que não são dele: a favor ou contra, de qualquer um. A Meta também acha o nome em imagens e vídeos. Não entram no gasto do candidato. Anúncios em que o nome só aparece dentro do nome de outro candidato ficam de fora.",
  },
  posts_by_day: {
    title: "Posts até o dia",
    text: "Posts das contas do candidato publicados até o fim do dia escolhido.",
  },
  own_ads_by_day: {
    title: "Anúncios próprios até o dia",
    text: "Anúncios do candidato que começaram até o fim do dia escolhido. \"No ar\" são os que ainda estavam sendo exibidos nesse dia.",
  },
  spend_by_day: {
    title: "Gasto nos anúncios até o dia",
    text: "Soma das faixas de gasto dos anúncios do candidato que começaram até o dia. A Meta só informa o gasto total de cada anúncio, não o de cada dia, então o anúncio conta inteiro desde o primeiro dia.",
  },
  estimated_counts: {
    title: "Visualizações, curtidas e comentários (estimados)",
    text: "O Instagram só mostra o total de cada post no dia em que o coletamos. Para os dias anteriores, estimamos com uma curva de crescimento tirada de um estudo sobre o Instagram (Thorgren e outros, 2024): cerca de metade chega nas 3 primeiras horas, 83% no primeiro dia e 96% na primeira semana. No dia da coleta, o número é o real. Visualizações só existem para vídeos; contas que escondem as curtidas ficam de fora delas.",
  },
  mentions_by_day: {
    title: "Menções até o dia",
    text: "Anúncios de outros que citam o candidato (veja \"Menções em anúncios de outros\") e que começaram até o fim do dia escolhido. Contamos todas.",
  },
  rankings: {
    title: "A lista",
    text: "Anúncios mais caros até o dia: os anúncios do candidato que começaram até o dia, pelo gasto (máximo da faixa). Anúncios no ar no dia: os que estavam sendo exibidos no dia, pelo gasto. Posts mais vistos: pelas visualizações estimadas no dia. Posts com mais curtidas e comentários: pela soma estimada das duas. Os filtros de tema e formato valem só para a lista, não para os números acima dela.",
  },
  map_share: {
    title: "Mapa do candidato",
    text: "Cada município é pintado pela parte dos votos válidos dele que foi para o candidato: quanto mais clara a cor, maior a parte. A cor é a do partido do candidato (numa comparação, se as duas forem parecidas, o segundo troca de cor). A escala vai até o valor que 95% dos municípios não passam, para poucos municípios fora da curva não apagarem as diferenças. Votos: TSE; contornos dos municípios: IBGE.",
  },
  office_map: {
    title: "Mapa do cargo",
    text: "Cada município é pintado pelo partido do candidato mais votado ali (TSE). Os 3 partidos que venceram em mais municípios aparecem na cor do partido (as cores da Wikipédia, ajustadas para o fundo escuro: mais claras e menos saturadas); quando duas são parecidas demais, a segunda troca de cor e a legenda avisa. Os outros ficam juntos em \"Outros partidos\". Contornos dos municípios: IBGE.",
  },
  chart_term_engagement: {
    title: "Termos com mais engajamento",
    text: "Para cada termo da nossa lista de temas encontrado nas legendas dos posts, somamos as curtidas e os comentários dos posts que o têm (contados no dia da coleta; quando a conta esconde as curtidas, só os comentários). Um post com dois termos conta nos dois. A mediana mostra o post típico, sem os virais puxarem o número.",
  },
  chart_theme_shares: {
    title: "Temas: parte dos posts",
    text: "Quantos dos posts do candidato têm ao menos um termo de cada tema, divididos pelo total de posts. Um post pode ter vários temas, então as partes não somam 100%. Ao comparar, os dois candidatos ficam lado a lado, cada um na sua cor.",
  },
  chart_theme_weeks: {
    title: "Temas semana a semana",
    text: "Os 5 temas presentes em mais posts do candidato, contados por semana (de segunda a domingo) pela data de publicação. A faixa dourada é o período oficial de campanha (16/08 a 25/10).",
  },
  chart_formats: {
    title: "Formatos",
    text: "Posts por formato (Reel, Imagem, Carrossel) e a mediana de curtidas mais comentários dos posts de cada formato, contados no dia da coleta. Dois gráficos, cada um com a sua escala.",
  },
  chart_term_network: {
    title: "Termos que aparecem juntos",
    text: "Os 20 termos encontrados em mais posts e anúncios próprios do candidato. Dois termos ficam ligados quando aparecem juntos em pelo menos 2 deles; a linha é mais grossa quanto mais vezes. Os termos ficam num círculo, do mais frequente em diante (o ponto maior aparece em mais posts e anúncios); passe o mouse num termo para destacar as ligações dele.",
  },
};

let openButton = null;
let box = null;

// `key`: one of EXPLANATIONS.
export function explanationButton(key) {
  const explanation = EXPLANATIONS[key];
  const button = textElement("button", "?", "explain-button");
  button.type = "button";
  button.setAttribute("aria-label", `Como foi calculado: ${explanation.title}`);
  button.setAttribute("aria-expanded", "false");
  button.title = "Como foi calculado";
  button.addEventListener("click", (event) => {
    event.stopPropagation();
    if (openButton === button) {
      closeExplanation(true);
      return;
    }
    openExplanation(button, explanation);
  });
  return button;
}

function openExplanation(button, explanation) {
  closeExplanation(false);
  const shown = explanationBox();
  shown.querySelector(".explanation-title").textContent = explanation.title;
  shown.querySelector(".explanation-text").textContent = explanation.text;
  // Inside an open window (a modal dialog), the box must be in it too, or it stays behind the window.
  const host = button.closest("dialog[open]") ?? document.body;
  if (shown.parentElement !== host) {
    host.append(shown);
  }
  shown.hidden = false;
  button.setAttribute("aria-expanded", "true");
  button.setAttribute("aria-controls", shown.id);
  openButton = button;
  placeBox(shown, button);
  shown.querySelector(".explanation-close").focus({ preventScroll: true });
}

function explanationBox() {
  if (box !== null) {
    return box;
  }
  box = document.createElement("div");
  box.id = "explanation-box";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-labelledby", "explanation-title");
  const title = textElement("p", "", "explanation-title");
  title.id = "explanation-title";
  const close = textElement("button", "Fechar", "explanation-close");
  close.type = "button";
  close.addEventListener("click", () => closeExplanation(true));
  box.append(title, textElement("p", "", "explanation-text"), close);
  box.addEventListener("click", (event) => event.stopPropagation());
  document.body.append(box);
  document.addEventListener("click", () => closeExplanation(false));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && openButton !== null) {
      closeExplanation(true);
    }
  });
  document.addEventListener("scroll", () => closeExplanation(false), { capture: true, passive: true });
  window.addEventListener("resize", () => closeExplanation(false));
  return box;
}

function placeBox(shown, button) {
  const anchor = button.getBoundingClientRect();
  const width = shown.offsetWidth;
  const height = shown.offsetHeight;
  const left = Math.min(Math.max(BOX_MARGIN, anchor.left - 12), window.innerWidth - width - BOX_MARGIN);
  const below = anchor.bottom + 6;
  const top = below + height <= window.innerHeight - BOX_MARGIN ? below : Math.max(BOX_MARGIN, anchor.top - height - 6);
  shown.style.left = `${left}px`;
  shown.style.top = `${top}px`;
}

// `giveFocusBack`: true when the reader closed it (the focus goes back to the "?" button).
function closeExplanation(giveFocusBack) {
  if (openButton === null) {
    return;
  }
  const button = openButton;
  openButton = null;
  box.hidden = true;
  button.setAttribute("aria-expanded", "false");
  if (giveFocusBack && button.isConnected) {
    button.focus({ preventScroll: true });
  }
}

export function withExplanation(element, key) {
  element.append(explanationButton(key));
  return element;
}
