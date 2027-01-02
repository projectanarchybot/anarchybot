/** The made-up people who share the demo program. */
import { startOfDay } from '../format'
import type { BotPeople, People, PeopleQuestion, Share, Workspace } from '../protocol'

const DAY_MS = 86_400_000
const YESTERDAY_EVENING = startOfDay(Date.now()) - DAY_MS + (18 * 60 + 20) * 60_000

/** What a tab of someone who only reads is told about who it is and about the others. */
export const asViewer: Pick<Workspace, 'me' | 'people' | 'modes'> = {
  me: { id: 'jo', role: 'viewer' },
  modes: [{ personId: 'jo', advanced: true }],
  people: [
    { id: 'owner', name: 'Marina' },
    { id: 'jo', name: 'Jo' },
  ],
}

/** The house of the drawings: the owner and the two who are asked who uses Dora. */
export const asHouse: Pick<Workspace, 'people'> = {
  people: [
    { id: 'owner', name: 'Marina' },
    { id: 'bia', name: 'Bia' },
    { id: 'caio', name: 'Caio' },
    { id: 'theo', name: 'Théo' },
  ],
}

const COMMON: People = {
  you: 'owner',
  people: [
    { id: 'owner', name: 'Marina', role: 'owner' },
    { id: 'bia', name: 'Bia', role: 'member', at: 'Tela de agenda no celular' },
    { id: 'jo', name: 'Jo', role: 'viewer', seenAt: YESTERDAY_EVENING },
  ],
  invitations: [{ id: 'caio', label: 'caio@exemplo.com', role: 'member', endsAt: Date.now() + 5 * DAY_MS, places: 1, used: 0 }],
  roles: [],
  public: true,
}

const DRAWN: People = {
  you: 'owner',
  people: [
    { id: 'owner', name: 'Marina', role: 'owner' },
    { id: 'bia', name: 'Bia', role: 'admin' },
    { id: 'caio', name: 'Caio', role: 'member' },
    { id: 'theo', name: 'Théo', role: 'member', roleId: 'filhos' },
  ],
  invitations: [],
  roles: [{ id: 'filhos', name: 'Filhos', role: 'member', answers: false, bots: ['dora', 'nina'] }],
  public: true,
}

/** The house of the drawing of the team, with somebody at the door. */
const CREW: People = {
  you: 'owner',
  people: [
    { id: 'owner', name: 'Marina', role: 'owner' },
    { id: 'bia', name: 'Bia', role: 'member' },
    { id: 'theo', name: 'Théo', role: 'member' },
  ],
  invitations: [],
  requests: [{ id: 'carla', name: 'Carla', at: Date.now() - 2 * 60_000 }],
  roles: [],
  public: true,
}

export class DemoPeople {
  #report: People
  #shares: Share[]
  /** Who uses each bot that was asked about. */
  #bots = new Map<string, BotPeople>()

  constructor(drawn: boolean, crew = false) {
    this.#report = crew ? CREW : drawn ? DRAWN : COMMON
    this.#shares = drawn ? ['shopping', 'calendar', 'bills'] : ['shopping', 'calendar']
    if (drawn) {
      const people = [
        { id: 'caio', changes: true },
        { id: 'theo', changes: false },
      ]
      this.#bots.set('dora', { owner: 'owner', sets: true, audience: 'chosen', people })
    }
  }

  answer(question: PeopleQuestion): People | BotPeople | Share[] | string {
    const { people, invitations, roles } = this.#report
    switch (question.type) {
      case 'invite': {
        const { label, role, places = 1, endsAt = Date.now() + 7 * DAY_MS } = question
        const id = label || `several-${invitations.length}`
        this.#report = { ...this.#report, invitations: [...invitations, { id, label, role, endsAt, places, used: 0 }] }
        return 'http://127.0.0.1:4173/#invite=demo'
      }
      case 'inviteLink':
        return 'http://127.0.0.1:4173/#invite=demo'
      case 'removeInvite':
        this.#report = { ...this.#report, invitations: invitations.filter((one) => one.id !== question.id) }
        break
      case 'setRole':
        this.#report = { ...this.#report, people: people.map((one) => (one.id === question.id ? { ...one, role: question.role, roleId: question.roleId } : one)) }
        break
      case 'putRole':
        this.#report = { ...this.#report, roles: [...roles.filter((one) => one.id !== question.named.id), question.named] }
        break
      case 'answerJoin': {
        const { requests = [] } = this.#report
        const asking = requests.find((one) => one.id === question.id)
        const joined = question.yes && asking ? [...people, { id: asking.id, name: asking.name, role: 'member' as const }] : people
        this.#report = { ...this.#report, people: joined, requests: requests.filter((one) => one !== asking) }
        break
      }
      case 'removeRole':
        this.#report = { ...this.#report, roles: roles.filter((one) => one.id !== question.id) }
        break
      case 'removePerson':
        this.#report = { ...this.#report, people: people.filter((one) => one.id !== question.id) }
        break
      case 'rename':
        this.#report = { ...this.#report, people: people.map((one) => (one.id === 'owner' ? { ...one, name: question.name } : one)) }
        break
      case 'botPeople':
        return this.#uses(question.agentId)
      case 'setBotPeople': {
        const { agentId, audience, people } = question
        const next = { ...this.#uses(agentId), audience, people }
        this.#bots.set(agentId, next)
        return next
      }
      case 'shares':
        return this.#shares
      case 'setShare':
        this.#shares = this.#shares.filter((one) => one !== question.share)
        if (question.on) this.#shares = [...this.#shares, question.share]
        return this.#shares
    }
    return this.#report
  }

  #uses(agentId: string): BotPeople {
    return this.#bots.get(agentId) ?? { owner: 'owner', sets: true, audience: 'everybody', people: [] }
  }
}
