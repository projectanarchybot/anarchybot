/** The made-up people who share the demo program. */
import { startOfDay } from '../format'
import type { People, PeopleQuestion, Workspace } from '../protocol'

const DAY_MS = 86_400_000
const YESTERDAY_EVENING = startOfDay(Date.now()) - DAY_MS + (18 * 60 + 20) * 60_000

/** What a tab of someone who only reads is told about who it is and about the others. */
export const asViewer: Pick<Workspace, 'me' | 'people' | 'modes'> = {
  me: { id: 'jo', role: 'viewer' },
  modes: [{ personId: 'jo', advanced: true }],
  people: [
    { id: 'owner', name: 'Rafa' },
    { id: 'jo', name: 'Jo' },
  ],
}

export class DemoPeople {
  #report: People = {
    you: 'owner',
    people: [
      { id: 'owner', name: 'Rafa', role: 'owner' },
      { id: 'bia', name: 'Bia', role: 'member', at: 'Tela de agenda no celular' },
      { id: 'jo', name: 'Jo', role: 'viewer', seenAt: YESTERDAY_EVENING },
    ],
    invitations: [{ id: 'caio', label: 'caio@exemplo.com', role: 'member', endsAt: Date.now() + 5 * DAY_MS }],
    public: true,
  }

  answer(question: PeopleQuestion): People | string {
    const { people, invitations } = this.#report
    switch (question.type) {
      case 'invite':
        this.#report = {
          ...this.#report,
          invitations: [...invitations, { id: question.label, label: question.label, role: question.role, endsAt: Date.now() + 7 * DAY_MS }],
        }
        return 'http://127.0.0.1:4173/#invite=demo'
      case 'inviteLink':
        return 'http://127.0.0.1:4173/#invite=demo'
      case 'removeInvite':
        this.#report = { ...this.#report, invitations: invitations.filter((one) => one.id !== question.id) }
        break
      case 'setRole':
        this.#report = { ...this.#report, people: people.map((one) => (one.id === question.id ? { ...one, role: question.role } : one)) }
        break
      case 'removePerson':
        this.#report = { ...this.#report, people: people.filter((one) => one.id !== question.id) }
        break
      case 'rename':
        this.#report = { ...this.#report, people: people.map((one) => (one.id === 'owner' ? { ...one, name: question.name } : one)) }
        break
    }
    return this.#report
  }
}
