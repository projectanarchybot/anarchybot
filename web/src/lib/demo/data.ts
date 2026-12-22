/** Made-up project used while the server does not exist. Same content as the approved drawing. */
import { PAGE } from '../conversation.svelte'
import type { Activity, Agent, Conversation, ConversationSummary, DiffLine, Folder, Message, Profile, Workspace } from '../protocol'

const at = (hour: number, minute: number): number => new Date().setHours(hour, minute, 0, 0)
const yesterday = (hour: number): number => at(hour, 0) - 86_400_000

export const agents: Agent[] = [
  { id: 'nina', name: 'Nina', role: 'Escreve o servidor', engine: 'claude', model: 'Opus 5.6', shape: 'domes', color: 'orange', spentUsd: 9.1, limitUsd: 20, freeSince: at(14, 32) },
  { id: 'ivo', name: 'Ivo', role: 'Revisa e testa', engine: 'claude', model: 'Sonnet 5.6', shape: 'leaf', color: 'green', freeSince: at(13, 52) },
  { id: 'tobias', name: 'Tobias', role: 'Cuida das integrações', engine: 'codex', model: 'GPT-5.6', shape: 'pinwheel', color: 'blue', freeSince: at(14, 10) },
  { id: 'dora', name: 'Dora', role: 'Desenha as telas', engine: 'codex', model: 'GPT-5.6', shape: 'ring', color: 'violet', freeSince: yesterday(17) },
]

const models: Workspace['models'] = { claude: ['Opus 5.6', 'Sonnet 5.6', 'Haiku 5.5'], codex: ['GPT-5.6', 'GPT-5.6 mini'] }

const instructions: Record<string, string> = {
  nina: 'Você cuida do servidor do agenda-facil, em Rust.\n\nAntes de mudar um arquivo, leia os testes que passam por ele. Depois de mudar, rode os testes e conte o resultado.\n\nExplique em português simples, em até cinco linhas.',
}

/** What the server keeps about each agent beyond what the workspace tells. */
export function profileOf({ id, name, role, engine, model, shape, color, limitUsd }: Agent): Profile {
  const tools = { files: true, commands: true, web: false, connectors: [] }
  return { name, role, engine, model, shape, color, limitUsd, tools, instructions: instructions[id] ?? '', autonomy: 'ask' }
}

const reviewing: Activity = {
  agentId: 'ivo',
  state: 'working',
  since: Date.now() - 46_000,
  detail: 'Lendo checkout.rs',
  task: 'revisando',
}

/** The other projects, each with what was talked about in it. */
export const elsewhere: Record<string, ConversationSummary[]> = {
  loja: [{ id: 'vitrine', title: 'Vitrine nova', agentIds: ['dora'], latest: 'Dora terminou ontem' }],
  site: [],
}

export const workspace: Workspace = {
  project: { id: 'agenda', name: 'agenda-facil', path: '~/projetos/agenda-facil' },
  projects: [
    { id: 'agenda', name: 'agenda-facil', path: '~/projetos/agenda-facil', conversations: 4 },
    { id: 'loja', name: 'loja-da-ana', path: '~/projetos/loja-da-ana', conversations: 1 },
    { id: 'site', name: 'site-pessoal', path: '~/sites/site-pessoal', conversations: 0 },
  ],
  models,
  agents,
  conversations: [
    { id: 'pix', title: 'Pix cobrado em dobro', agentIds: ['nina', 'ivo'], latest: 'Nina espera você', waiting: 1 },
    { id: 'whatsapp', title: 'Lembrete por WhatsApp', agentIds: ['tobias'], latest: 'Tobias quer instalar algo', waiting: 1 },
    { id: 'agenda', title: 'Tela de agenda no celular', agentIds: ['dora', 'ivo'], latest: 'Dora terminou ontem', waiting: 0 },
    { id: 'dependencias', title: 'Atualizar dependências', agentIds: ['tobias'], latest: 'Tobias terminou na sexta', waiting: 0 },
  ],
  spend: { usedUsd: 18.4, limitUsd: 50 },
  live: [{ conversationId: 'pix', activity: reviewing }],
}

const changed: DiffLine[] = [
  { number: 41, kind: 'same', text: 'pub async fn cobrar(pedido: &Pedido) -> Result<Cobranca> {' },
  { number: 42, kind: 'removed', text: '    let id = Uuid::new_v4();' },
  { number: 42, kind: 'added', text: '    let id = pedido.chave_unica();' },
  { number: 43, kind: 'added', text: '    if let Some(feita) = buscar(&id).await? {' },
  { number: 44, kind: 'added', text: '        return Ok(feita);' },
  { number: 45, kind: 'added', text: '    }' },
  { number: 46, kind: 'same', text: '    pix::criar(id, pedido.valor).await' },
]

const before = `use crate::{pedido::Pedido, pix, Result};

/// Uma cobrança feita no banco.
#[derive(Debug, Clone)]
pub struct Cobranca {
    pub id: Uuid,
    pub valor: Centavos,
    pub situacao: Situacao,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacao {
    Aberta,
    Paga,
    Vencida,
}

impl Cobranca {
    pub fn esta_aberta(&self) -> bool {
        self.situacao == Situacao::Aberta
    }
}

/// Procura uma cobrança já feita com este identificador.
async fn buscar(id: &Uuid) -> Result<Option<Cobranca>> {
    let linha = banco::ler()
        .cobranca(id)
        .await?;
    Ok(linha.map(Cobranca::from))
}

pub async fn cancelar(id: &Uuid) -> Result<()> {
    if let Some(cobranca) = buscar(id).await? {
        if cobranca.esta_aberta() {
            pix::cancelar(id).await?;
        }
    }
    Ok(())
}
`

export const wholeFile: DiffLine[] = [
  ...before.split('\n').map((text, index): DiffLine => ({ number: index + 1, kind: 'same', text })),
  ...changed,
  { number: 47, kind: 'same', text: '}' },
]

export const pix: Conversation = {
  id: 'pix',
  title: 'Pix cobrado em dobro',
  agentIds: ['nina', 'ivo'],
  hasOlder: false,
  messages: [
    {
      id: 'pix-1',
      at: at(14, 31),
      text: 'O Pix cobra duas vezes quando a pessoa aperta o botão de novo. @Nina, acha a causa e corrige? @Ivo, revisa depois.',
    },
    {
      id: 'pix-2',
      agentId: 'nina',
      at: at(14, 32),
      text: 'Achei. Cada toque no botão cria uma cobrança com identificador novo. Agora o identificador vem do pedido, então o segundo toque devolve a cobrança que já existe.',
      steps: [
        { id: 'a', label: 'Leu checkout.rs e mais 2 arquivos', status: 'done', tookMs: 800 },
        { id: 'b', label: 'Mudou checkout.rs', status: 'done', added: 4, removed: 1 },
        { id: 'c', label: 'Rodou 38 testes de pagamento', status: 'done', tookMs: 12_000 },
      ],
      approval: {
        id: 'envio',
        title: 'Nina quer enviar o código',
        consequence: 'Um commit vai para o repositório. Nada é publicado ainda.',
        command: 'git push origin corrige-pix',
      },
    },
    {
      id: 'pix-3',
      agentId: 'ivo',
      at: at(14, 33),
      text: 'A correção está certa. Falta só um caso: a pessoa muda o valor do pedido e paga de novo. Estou conferindo se ',
      open: true,
    },
  ],
  activities: [
    reviewing,
    { agentId: 'nina', state: 'waiting', detail: 'Enviar o código', messageId: 'pix-2' },
  ],
  changes: {
    agentId: 'nina',
    branch: 'corrige-pix',
    files: [{ path: 'src/checkout.rs', added: 4, removed: 1, lines: changed }],
    testsPassed: 38,
    reviews: [{ agentId: 'ivo', text: 'A busca pela cobrança já feita vem antes de criar. Está certo.' }],
    approvalMessageId: 'pix-2',
  },
  attachments: [
    { id: 'comprovante', name: 'comprovante.png', bytes: 240_000, kind: 'image' },
    { id: 'log', name: 'pagamentos.log', bytes: 1_200_000, kind: 'text' },
  ],
}

export const whatsapp: Conversation = {
  id: 'whatsapp',
  title: 'Lembrete por WhatsApp',
  agentIds: ['tobias'],
  hasOlder: false,
  messages: [
    { id: 'zap-1', at: at(13, 58), text: 'Avisar o cliente um dia antes da consulta, por WhatsApp.' },
    {
      id: 'zap-2',
      agentId: 'tobias',
      at: at(13, 59),
      text: 'Dá para fazer com a API oficial. Preciso de uma biblioteca que ainda não está no projeto.',
      steps: [{ id: 'a', label: 'Leu 4 arquivos de agenda', status: 'done', tookMs: 1300 }],
      approval: {
        id: 'instalar',
        title: 'Tobias quer instalar uma biblioteca',
        consequence: 'O projeto passa a depender de whatsapp-cloud.',
        command: 'cargo add whatsapp-cloud',
      },
    },
  ],
  activities: [{ agentId: 'tobias', state: 'waiting', detail: 'Instalar uma biblioteca', messageId: 'zap-2' }],
  attachments: [],
}

const dependencias: Conversation = {
  id: 'dependencias',
  title: 'Atualizar dependências',
  agentIds: ['tobias'],
  hasOlder: false,
  messages: [
    { id: 'dep-1', at: at(9, 12), text: 'Atualiza as dependências que não quebram nada.' },
    {
      id: 'dep-2',
      agentId: 'tobias',
      at: at(9, 20),
      text: 'Atualizei 11 bibliotecas. Duas ficaram de fora porque mudam a forma de usar:\n\n- `axum`: troca a assinatura das rotas\n- `rusqlite`: exige uma versão nova do SQLite\n\nPosso cuidar delas em conversas separadas.',
      steps: [{ id: 'a', label: 'Rodou 212 testes', status: 'done', tookMs: 74_000 }],
    },
  ],
  activities: [],
  attachments: [],
}

/** The folders of the made-up computer, by the folder that holds them. */
export const folders: Record<string, Folder[]> = Object.fromEntries(
  Object.entries({
    '~': ['loja-antiga', 'projetos', 'sites'],
    '~/projetos': ['agenda-facil', 'loja-da-ana', 'painel-vendas', 'robo-de-precos'],
    '~/sites': ['site-pessoal'],
  }).map(([parent, names]) => [parent, names.map((name) => ({ name, path: `${parent}/${name}` }))]),
)

/** A folder the program is not allowed to read. */
export const LOCKED_FOLDER = '~/loja-antiga'

const LONG = 600

/** A conversation long enough to notice anything that grows with its size. */
const history: Message[] = Array.from({ length: LONG }, (_, index): Message => {
  const base = { id: `agenda-${index}`, at: at(8, 0) + index * 60_000 }
  if (index % 3 === 0) return { ...base, text: `Pedido ${index / 3 + 1}: ajusta a tela de agenda para caber no celular.` }
  if (index % 3 === 1) {
    return {
      ...base,
      agentId: 'dora',
      text: `Ajustei. O que mudou:\n\n1. A **semana** virou uma lista por dia\n2. O botão de marcar ficou fixo embaixo\n\n\`\`\`css\n.dia {\n  display: grid;\n  gap: 12px;\n}\n\`\`\`\n\nVeja se o espaço entre os dias ficou bom.`,
      steps: [{ id: 'a', label: 'Mudou agenda.css', status: 'done', added: 12, removed: 5 }],
    }
  }
  return { ...base, agentId: 'ivo', text: 'Conferi em três tamanhos de tela. Nada quebrou.' }
})

const agenda: Conversation = {
  id: 'agenda',
  title: 'Tela de agenda no celular',
  agentIds: ['dora', 'ivo'],
  hasOlder: true,
  messages: history.slice(-PAGE),
  activities: [],
  attachments: [],
}

const vitrine: Conversation = {
  id: 'vitrine',
  title: 'Vitrine nova',
  agentIds: ['dora'],
  hasOlder: false,
  messages: [{ id: 'vitrine-1', at: yesterday(16), text: 'Monta a vitrine nova da loja.' }],
  activities: [],
  attachments: [],
}

export const conversations: Conversation[] = [pix, whatsapp, agenda, dependencias, vitrine]

export function olderThan(messageId: string): { messages: Message[]; hasOlder: boolean } {
  const end = history.findIndex((message) => message.id === messageId)
  const start = Math.max(0, end - PAGE)
  return { messages: history.slice(start, Math.max(0, end)), hasOlder: start > 0 }
}

/** Every state of the pill, all in one conversation. */
export const states: Conversation = {
  ...pix,
  activities: [
    reviewing,
    { agentId: 'nina', state: 'limit', usedUsd: 20, limitUsd: 20 },
    { agentId: 'tobias', state: 'failed', kind: 'signedOut', message: 'codex: login expired' },
    { agentId: 'dora', state: 'queued', position: 2, afterAgentId: 'ivo' },
  ],
}

export const replies: Record<string, string> = {
  nina: 'Vou olhar isso agora. O caminho é curto:\n\n1. O pedido guarda a chave quando nasce.\n2. O pagamento usa **sempre** essa chave.\n\n```rust\nlet id = pedido.chave_unica();\n```\n\nDepois rodo os testes de `checkout` e volto com o resultado.',
  ivo: 'Conferi. O caso que faltava é o valor mudar entre um toque e outro, e ele também está coberto: valor diferente gera outra chave.',
  tobias: 'Entendi. A integração fica separada do pagamento, então nada do que já funciona muda.',
  dora: 'Boa. Deixo o botão desligado enquanto a cobrança está saindo, para o segundo toque nem acontecer.',
}

/** An answer that tries to run code and to call another site. */
export const hostile: Conversation = {
  ...dependencias,
  messages: [
    {
      id: 'hostile',
      agentId: 'tobias',
      at: at(9, 20),
      text: 'Veja: <img src=x onerror="alert(1)"> e [clique](javascript:alert(1)) e ![pixel](https://example.com/p.png?q=segredo) e [site](https://example.com).\n\n<script>alert(1)</script>\n\n<iframe src="https://example.com"></iframe>',
    },
  ],
}
