/** The sites, the card and the details of the approved drawings of the passwords. */
import type { Approval, BrowserProfile, Conversation, Kept, KeptAsideQuestion, KeptQuestion, Request, SignedSite, Workspace } from '../protocol'
import { at, models, workspace } from './data'
import { replaced, without } from './settings'

const none = { name: '', phone: '', email: '', street: '', city: '', region: '', postcode: '' }

/** A password with no second step. */
const plain = { hasKey: false, byMail: false, askEach: false }

const drawn: Kept = {
  sites: [
    { ...plain, id: 'mercado', site: 'https://mercadoexemplo.com', user: 'marina', agentIds: ['rui'], used: { at: at(9, 12), bot: 'Rui', conversation: 'Compra da semana' } },
    { ...plain, id: 'luz', site: 'https://luz.exemplo.com', user: 'marina', agentIds: ['tobias'] },
    { ...plain, id: 'escola', site: 'https://escola.exemplo.com', user: 'marina', agentIds: [] },
  ],
  card: { holder: 'Marina', expiry: '08/29', tail: '4021', currency: 'BRL' },
  details: { ...none, name: 'Marina', street: 'Rua das Acácias, 120' },
  hidden: [],
}

/** The code on the back that makes the demonstration say the amount of the page changed. */
const CHANGED_AMOUNT = '000'

const form = (id: string, kind: 'signIn' | 'pay', target: string, command?: string): Approval => ({
  id,
  kind,
  target,
  command,
  expiresAt: Date.now() + 40 * 60_000,
})

const asked = (conversationId: string, title: string, agentId: string, approval: Approval): Request => ({
  conversationId,
  projectId: 'casa',
  title,
  messageId: `${conversationId}-2`,
  agentId,
  at: at(9, 41),
  approval,
})

const requests: Request[] = [
  asked('luz', 'Conta de luz', 'tobias', form('luz-entrar', 'signIn', 'luz.exemplo.com')),
  asked('petshop', 'Ração do Rex', 'dora', form('petshop-pagar', 'pay', 'petshop.exemplo.com', 'R$ 84,90')),
]

const said: Record<string, [asked: string, answered: string]> = {
  luz: ['Baixe a conta de luz deste mês.', 'Cheguei na página de entrada da conta de luz.'],
  petshop: ['Compre a ração do Rex.', 'A ração está no carrinho.'],
}

export const sitesConversations: Conversation[] = requests.map(({ conversationId: id, title, agentId, approval }) => ({
  id,
  title,
  agentIds: [agentId],
  hasOlder: false,
  messages: [
    { id: `${id}-1`, at: at(9, 40), text: said[id]![0] },
    { id: `${id}-2`, agentId, at: at(9, 41), text: said[id]![1], approval },
  ],
  activities: [{ agentId, state: 'waiting', since: at(9, 41), messageId: `${id}-2`, approval }],
}))

/** A purchase a bot made without asking, as it is told in its conversation. */
export const paidConversations: Conversation[] = [
  {
    id: 'racao',
    title: 'Ração do Bidu',
    agentIds: ['rui'],
    hasOlder: false,
    messages: [
      { id: 'racao-1', at: at(9, 40), text: 'Compre a ração do Bidu.' },
      {
        id: 'racao-2',
        agentId: 'rui',
        at: at(9, 41),
        text: 'Comprei. Chega na quinta.',
        card: { paid: [{ agentId: 'rui', currency: 'BRL', cents: 18490, left: 31510, what: 'Ração do Bidu', site: 'https://mercado.exemplo.com' }] },
      },
    ],
    activities: [],
  },
]

/** A bot asking where the person is, and the profiles of the browser, as their drawing shows them. */
const whereabouts: Approval = {
  id: 'farmacia-onde',
  kind: 'location',
  target: 'Para achar uma farmácia aberta perto',
  reason: 'Para achar uma farmácia aberta perto',
  command: 'street',
  expiresAt: Date.now() + 40 * 60_000,
}

export const nearbyConversations: Conversation[] = [
  {
    id: 'farmacia',
    title: 'Farmácia perto',
    agentIds: ['dora'],
    hasOlder: false,
    messages: [
      { id: 'farmacia-1', at: at(9, 40), text: 'Ache uma farmácia aberta perto de mim.' },
      { id: 'farmacia-2', agentId: 'dora', at: at(9, 41), text: 'Preciso saber onde você está.', approval: whereabouts },
    ],
    activities: [],
  },
]

export const nearbyProfiles: BrowserProfile[] = [
  { id: 'first', name: '', color: 'blue', owner: 'owner', private: false, proxy: null, proxyUser: null, hasPassword: false, agentIds: ['tobias', 'dora', 'rui'] },
  { id: 'trabalho', name: 'Trabalho', color: 'orange', owner: 'owner', private: true, proxy: 'https://saida.exemplo.com:8080', proxyUser: null, hasPassword: false, agentIds: ['ivo'] },
]

export const sitesWorkspace: Workspace = {
  project: { id: 'casa', name: 'assistant', path: '~/assistant' },
  projects: workspace.projects,
  models,
  browser: true,
  agents: [
    { id: 'tobias', name: 'Tobias', role: 'Cuida das contas', engine: 'claude', model: 'Sonnet 5.6', shape: 'clover', color: 'blue', browses: true },
    { id: 'rui', name: 'Rui', role: 'Pesquisas e viagens', engine: 'claude', model: 'Sonnet 5.6', shape: 'burst', color: 'yellow', browses: true },
    { id: 'dora', name: 'Dora', role: 'Casa e compras', engine: 'claude', model: 'Sonnet 5.6', shape: 'shield', color: 'pink', browses: true },
  ],
  modes: [{ personId: 'owner', advanced: false, assistantId: 'tobias', callsMe: 'Marina' }],
  conversations: requests.map(({ conversationId: id, title, agentId }) => ({ id, title, agentIds: [agentId], latest: title, waiting: 1 })),
  requests,
  live: [],
}

export const paidWorkspace: Workspace = {
  ...sitesWorkspace,
  requests: [],
  conversations: paidConversations.map(({ id, title, agentIds }) => ({ id, title, agentIds, latest: title })),
}

export const nearbyWorkspace: Workspace = {
  ...sitesWorkspace,
  agents: [...sitesWorkspace.agents, { id: 'ivo', name: 'Ivo', role: 'Trabalho', engine: 'claude', model: 'Sonnet 5.6', shape: 'leaf', color: 'green' }],
  requests: [asked('farmacia', 'Farmácia perto', 'dora', whereabouts)],
  conversations: nearbyConversations.map(({ id, title, agentIds }) => ({ id, title, agentIds, latest: title })),
}

const exampleCertificate = () => ({
  id: '',
  name: 'MARINA EXEMPLO',
  holder: 'person' as const,
  number: '***.000.000-**',
  until: Date.now() + 200 * 24 * 60 * 60_000,
  agentIds: [],
})

/** Plays the part of the server for what a person keeps. */
export class DemoKept {
  #kept: Kept

  constructor(isNew: boolean) {
    this.#kept = isNew ? { sites: [], details: none, hidden: [] } : drawn
  }

  ask(question: KeptQuestion): Kept {
    const kept = this.#kept
    switch (question.type) {
      case 'putSitePassword': {
        const { id, site, user, agentIds, codeKey, byMail, askEach } = question
        const before = kept.sites.find((one) => one.id === id) ?? plain
        const second = { hasKey: codeKey === undefined ? before.hasKey : codeKey !== '', byMail: byMail ?? before.byMail, askEach: askEach ?? before.askEach }
        this.#kept = { ...kept, sites: replaced(kept.sites, { ...second, id, site: addressOf(site), user, agentIds }) }
        break
      }
      case 'removeSitePassword':
        this.#kept = { ...kept, sites: without(kept.sites, question.id) }
        break
      case 'putCertificate': {
        const { id, file, password, agentIds } = question
        const certificates = kept.certificates ?? []
        const before = certificates.find((one) => one.id === id)
        // The demonstration opens no file: one password stands for the wrong one.
        const certificateProblem = file !== undefined && password === 'errada' ? 'wrongPassword' : undefined
        this.#kept = certificateProblem
          ? { ...kept, certificateProblem }
          : { ...kept, certificateProblem, certificates: replaced(certificates, { ...(before ?? exampleCertificate()), id, agentIds }) }
        break
      }
      case 'removeCertificate':
        this.#kept = { ...kept, certificates: without(kept.certificates ?? [], question.id) }
        break
      case 'importSitePasswords':
        this.#kept = {
          ...kept,
          sites: question.entries.reduce(
            (sites, { site, user }) => replaced(sites, { ...plain, id: `${site}-${user}`, site: addressOf(site), user, agentIds: [] }),
            kept.sites,
          ),
        }
        break
      case 'putCard': {
        const { holder, expiry, number } = question
        this.#kept = { ...kept, card: { currency: 'BRL', ...kept.card, holder, expiry, tail: number.slice(-4) } }
        break
      }
      case 'removeCard':
        this.#kept = { ...kept, card: undefined }
        break
      case 'setCardCeilings': {
        const { currency, eachLimit, dayLimit } = question
        if (kept.card) this.#kept = { ...kept, card: { ...kept.card, currency, eachLimit, dayLimit } }
        break
      }
      case 'setHiddenWord': {
        const others = kept.hidden.filter((one) => one !== question.word.toLowerCase())
        this.#kept = { ...kept, hidden: question.hide ? [...others, question.word.toLowerCase()] : others }
        break
      }
      case 'putPersonalData':
        this.#kept = { ...kept, details: question.data }
    }
    return this.#kept
  }

  /** Whether the page takes what was written in the form of a request. */
  takes(code: string): boolean {
    return code !== CHANGED_AMOUNT
  }
}

const addressOf = (site: string): string => (site.includes('://') ? site : `https://${site}`)

const DAY = 86_400_000

/** What the browsers of the bots and the messages keep aside, as the drawings have it. */
export class DemoKeptAside {
  #signed: SignedSite[]
  /** Only the scene of the passwords has addresses opened before. */
  #opened: boolean

  constructor(isNew: boolean, opened: boolean) {
    this.#opened = opened
    const ago = (days: number) => Date.now() - days * DAY
    this.#signed = isNew
      ? []
      : [
          { site: 'mercado.exemplo.com', agentIds: ['dora'], since: ago(9), usedAt: ago(0) },
          { site: 'escola.exemplo.com', agentIds: ['rui'], since: ago(3), usedAt: ago(3) },
          { site: 'hospedagem.exemplo.com', agentIds: ['tobias'], since: ago(21), usedAt: ago(21) },
        ]
  }

  ask(question: KeptAsideQuestion): SignedSite[] | string[] {
    switch (question.type) {
      case 'leaveSite':
        this.#signed = question.site === undefined ? [] : this.#signed.filter((one) => one.site !== question.site)
        return this.#signed
      case 'signedInSites':
        return this.#signed
      case 'visitedAddresses':
        return this.#opened ? this.#signed.map((one) => one.site) : []
      case 'uncover':
        return ['exemplo-Senha-1234']
    }
  }
}
