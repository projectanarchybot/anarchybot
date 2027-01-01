/** A house where more than one works on the same things, as the drawing of the team shows it. */
import type { Item, PersonUse, TaskPerson, TaskTeam, TeamworkQuestion, Workspace } from '../protocol'
import { thing } from './board'
import { dayWorkspace } from './day'
import { replaced } from './settings'

export const crewWorkspace: Workspace = {
  ...dayWorkspace,
  people: [
    { id: 'owner', name: 'Marina' },
    { id: 'bia', name: 'Bia' },
    { id: 'theo', name: 'Théo' },
  ],
}

export const partyCard: Item = thing('festa', 'Festa do Théo', { stage: 'doing', agentId: 'dora' })

const one = (who: string, name: string, more: Partial<TaskPerson> = {}): TaskPerson => ({ who, name, bot: false, leads: false, done: false, returned: 0, ...more })

/** A task Bia asked for, where the owner has a part to hand in. */
export const fairCard: Item = thing('feira', 'Feira de ciências', { stage: 'todo', owner: 'bia' })

const ASKED_OF_ME: TaskTeam = {
  people: [one('bia', 'Bia', { leads: true }), one('owner', 'Marina')],
  deliveries: [],
  others: [],
  manages: false,
  checks: false,
}

const NOBODY: TaskTeam = { people: [], deliveries: [], others: [], manages: false, checks: false }

export class DemoCrew {
  #team: TaskTeam = {
    people: [one('owner', 'Marina', { leads: true }), one('bia', 'Bia'), one('dora', 'Dora', { bot: true })],
    deliveries: [
      {
        id: 'convidados',
        who: 'bia',
        name: 'Bia',
        bot: false,
        text: 'Lista de convidados, 34 nomes',
        files: [{ id: 'convidados', name: 'convidados.xlsx', bytes: 18_400, attachment: false }],
        at: Date.now() - 12 * 60_000,
        why: '',
      },
    ],
    others: [one('theo', 'Théo')],
    manages: true,
    checks: true,
  }
  #use: PersonUse[] = [
    { id: 'owner', name: 'Marina', usedUsd: 5.1, owner: true },
    { id: 'bia', name: 'Bia', usedUsd: 9.1, limitUsd: 20, owner: false },
    { id: 'theo', name: 'Théo', usedUsd: 4.2, limitUsd: 5, owner: false },
  ]
  #drawn: boolean

  constructor(drawn: boolean) {
    this.#drawn = drawn
  }

  answer(question: TeamworkQuestion): TaskTeam | PersonUse[] | undefined {
    const team = this.#team
    switch (question.type) {
      case 'taskTeam':
        if (!this.#drawn) return NOBODY
        if (question.id === fairCard.id) return ASKED_OF_ME
        return question.id === partyCard.id ? team : NOBODY
      case 'peopleUse':
        return this.#drawn ? this.#use : []
      case 'setPersonLimit':
        this.#use = this.#use.map((person) => (person.id === question.id ? { ...person, limitUsd: question.limitUsd } : person))
        return this.#use
      case 'joinTask': {
        const joining = team.others.find((person) => person.who === question.who)
        if (joining) this.#team = { ...team, people: [...team.people, joining], others: team.others.filter((person) => person !== joining) }
        break
      }
      case 'leaveTask': {
        const leaving = team.people.find((person) => person.who === question.who)
        if (leaving) this.#team = { ...team, people: team.people.filter((person) => person !== leaving), others: [...team.others, leaving] }
        break
      }
      case 'leadTask':
        this.#team = { ...team, people: team.people.map((person) => ({ ...person, leads: person.who === question.who })) }
        break
      case 'finishPart':
        this.#team = { ...team, people: team.people.map((person) => (person.who === question.who ? { ...person, done: question.done } : person)) }
        break
      case 'judge': {
        const delivery = team.deliveries.find((each) => each.id === question.delivery)
        if (!delivery) break
        const returned = question.approved ? 0 : 1
        this.#team = {
          ...team,
          deliveries: replaced(team.deliveries, { ...delivery, approved: question.approved, why: question.why }),
          people: team.people.map((person) => (person.who === delivery.who ? { ...person, done: question.approved, returned: person.returned + returned } : person)),
        }
      }
    }
    return undefined
  }
}
