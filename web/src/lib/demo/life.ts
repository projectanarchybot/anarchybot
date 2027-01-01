/** The calendars and the e-mail of the demonstration, as the drawings of Agenda and E-mail show them. */
import {
  Refusal,
  type Calendar,
  type CalendarEvent,
  type CalendarQuestion,
  type FreeBusyChoices,
  type Item,
  type MailAccount,
  type MailAwaited,
  type MailDraft,
  type MailDraftInput,
  type MailLeaving,
  type MailMessage,
  type MailQuestion,
  type MailRule,
  type Request,
  type Workspace,
} from '../protocol'
import { newId } from '../route'
import { at, DAY, yesterday } from './data'
import { dayWorkspace } from './day'
import { thing } from './board'
import { replaced, without } from './settings'

/** The instant of an hour of a day of this week, Monday being 0. */
function onWeek(day: number, hour: number, minute = 0): number {
  const today = new Date()
  return new Date(at(hour, minute)).setDate(today.getDate() - ((today.getDay() + 6) % 7) + day)
}

const calendar = (id: string, name: string, kind: Calendar['kind'] = 'caldav'): Calendar => ({ id, name, kind, host: 'agenda.exemplo.com', ...(kind === 'caldav' && { account: 'marina@exemplo.com' }) })

const CALENDARS: Calendar[] = [calendar('pessoal', 'Pessoal'), calendar('escola', 'Escola do Théo'), calendar('academia', 'Academia', 'ics')]

function event(calendarId: string, day: number, hour: number, hours: number, title: string, more: Partial<CalendarEvent> = {}): CalendarEvent {
  const startAt = onWeek(day, Math.floor(hour), (hour % 1) * 60)
  const source = CALENDARS.find((one) => one.id === calendarId)!
  return {
    id: `${calendarId}-${day}-${hour}`,
    calendarId,
    calendar: source.name,
    title,
    startAt,
    endAt: startAt + hours * 3_600_000,
    repeats: false,
    editable: source.kind === 'caldav',
    ...more,
  }
}

const events = (): CalendarEvent[] => [
  event('pessoal', 0, 9, 1, 'Reunião do time'),
  event('academia', 0, 18, 1, 'Pilates'),
  event('pessoal', 1, 14, 1, 'Dentista', { place: 'Rua Augusta, 900', notes: 'Leve a carteirinha do plano' }),
  event('pessoal', 2, 10, 2, 'Relatório do mês'),
  event('academia', 2, 18, 1, 'Pilates'),
  event('escola', 3, 9, 1, 'Passeio do Théo'),
  event('escola', 5, 10, 1.5, 'Natação do Théo'),
]

const dayOfWeek = (day: number): string => new Intl.DateTimeFormat('en-CA').format(onWeek(day, 12))

/** The things with a date that the week shows. */
export const lifeThings = (): Item[] => [
  thing('presente', 'Presente da mamãe', { kind: 'reminder', day: dayOfWeek(1), dueAt: onWeek(1, 18) }),
  thing('almoco', 'Almoço na mamãe', { kind: 'reminder', day: dayOfWeek(6), dueAt: onWeek(6, 12) }),
]

const proposal: Request = {
  conversationId: 'dentista',
  projectId: 'casa',
  title: 'Revisão do carro',
  messageId: 'revisao',
  agentId: 'nina',
  at: at(9, 10),
  approval: {
    id: 'revisao',
    kind: 'tool',
    target: 'calendar_put',
    command: `Add to: Pessoal\nRevisão do carro\n${dayOfWeek(3)} 15:00 to ${dayOfWeek(3)} 16:00`,
    reason: 'É o primeiro horário livre em que a oficina atende.',
    expiresAt: at(23, 59),
  },
}

export const lifeWorkspace: Workspace = {
  ...dayWorkspace,
  requests: [proposal],
  calendarOf: ['owner'],
  mailOf: ['owner'],
}

export const ACCOUNTS: MailAccount[] = [
  { id: 'pessoal', name: 'Pessoal', address: 'marina@exemplo.com', signature: 'Marina Souza\n(11) 5555-0134', otherAddress: 'contato@exemplo.com', useOther: false },
  { id: 'trabalho', name: 'Trabalho', address: 'marina.trabalho@exemplo.com', signature: '', otherAddress: '', useOther: false },
]

function message(id: string, account: string, name: string, address: string, subject: string, when: number, text: string, more: Partial<MailMessage> = {}): MailMessage {
  return {
    id,
    accountId: account,
    account: ACCOUNTS.find((one) => one.id === account)!.name,
    from: { name, address },
    subject,
    at: when,
    seen: false,
    newsletter: false,
    unsubscribe: false,
    starred: false,
    to: ['marina@exemplo.com'],
    cc: [],
    text,
    cut: false,
    files: [],
    original: false,
    ...more,
  }
}

const newsletter = (id: string, name: string, hour: number): MailMessage =>
  message(id, 'pessoal', name, `news@${id}.exemplo.com`, 'Novidades da semana', at(hour, 0) - DAY, 'Ofertas.', {
    newsletter: true,
    unsubscribe: true,
  })

const inbox = (): MailMessage[] => [
  message('p.i.1.4', 'pessoal', 'Escola Girassol', 'escola@exemplo.com', 'Confirmação do passeio', at(9, 12), 'Bom dia, famílias. Pedimos que confirmem até hoje a presença no passeio ao jardim botânico, na quinta, das 9:00 às 12:00. Cada criança leva o próprio lanche.', {
    files: [
      { part: '2', name: 'autorizacao.pdf', bytes: 180_000, program: false },
      { part: '3', name: 'mapa.jpg', bytes: 1_200_000, program: false },
    ],
    original: true,
  }),
  message('p.i.1.3', 'pessoal', 'Carla Mendes', 'carla@exemplo.com', 'Jantar de sábado', yesterday(19), 'Vocês vêm jantar no sábado?'),
  message('p.i.1.2', 'pessoal', 'Correios', 'aviso@correios.exemplo.com', 'Sua encomenda chega amanhã', at(8, 40), 'Sua encomenda chega amanhã.', { seen: true }),
  message('t.i.1.1', 'trabalho', 'Banco', 'aviso@banco.exemplo.com', 'Sua fatura fechou', at(7, 5), 'Sua fatura fechou.', { seen: true }),
  newsletter('loja', 'Loja Aurora', 12),
  newsletter('viagens', 'Viagens Já', 11),
  newsletter('cursos', 'Cursos Livres', 10),
  newsletter('mercado', 'Mercado da Esquina', 9),
]

function draft(id: string, to: string, subject: string, answers: string, changedAt: number, text: string): MailDraft {
  return { id, accountId: 'pessoal', to: [to], cc: [], bcc: [], subject, text, answers, agentId: 'ivo', conversationId: 'escola', changedAt, signed: true, everyone: [], files: [] }
}

const drafts = (): MailDraft[] => [
  {
    ...draft('escola', 'Escola Girassol <escola@exemplo.com>', 'Re: Confirmação do passeio', 'p.i.1.4', at(9, 20), 'Bom dia! Confirmo a presença do Théo no passeio de quinta. Ele leva o lanche de casa. Lembro que ele tem alergia a amendoim. Obrigada, Marina'),
    everyone: ['Professora Ana <ana@exemplo.com>', 'Rafael Souza <rafael@exemplo.com>'],
  },
  draft('carla', 'Carla Mendes <carla@exemplo.com>', 'Re: Jantar de sábado', 'p.i.1.3', at(9, 18), 'Vamos sim! Levamos a sobremesa.'),
]

const awaited = (): MailAwaited[] => [
  {
    accountId: 'pessoal',
    messageId: 'oficina@exemplo.com',
    recipient: 'oficina@exemplo.com',
    name: 'Oficina do Zé',
    subject: 'Orçamento da revisão',
    sentAt: at(10, 0) - 5 * DAY,
    chaseAt: at(10, 0) + DAY,
  },
]

type Invited = Extract<CalendarQuestion, { type: 'inviteToEvent' | 'freeBusyChoices' | 'setFreeBusy' | 'freeBusy' }>
type Calendars = Exclude<CalendarQuestion, Invited | { type: 'agenda' | 'newCalendarFeed' | 'endCalendarFeed' }>

/** What the calendar and the e-mail hold while the demonstration runs. */
export class DemoLife {
  calendars: Calendar[]
  #events: CalendarEvent[]
  accounts: MailAccount[]
  #inbox: MailMessage[]
  #drafts: MailDraft[]
  #awaited: MailAwaited[]
  /** The folders of the person, and what was put in each. */
  #folders: { name: string; count: number }[] = [
    { name: 'Escola', count: 7 },
    { name: 'Casa', count: 3 },
  ]
  #rules: MailRule[] = []
  #freeBusy: FreeBusyChoices = { viewers: [], open: ['caio'] }
  /** What was sent a moment ago, and until when it may be stopped. */
  #held: { draft: MailDraft; until: number }[] = []

  constructor(linked: boolean) {
    this.calendars = linked ? CALENDARS : []
    this.#events = linked ? events() : []
    this.accounts = linked ? ACCOUNTS : []
    this.#inbox = linked ? inbox() : []
    this.#drafts = linked ? drafts() : []
    this.#awaited = linked ? awaited() : []
  }

  /** The events of the days asked for. */
  eventsBetween(from: string, to: string): CalendarEvent[] {
    const day = new Intl.DateTimeFormat('en-CA')
    return this.#events.filter((one) => day.format(one.startAt) >= from && day.format(one.startAt) <= to)
  }

  /** Guests of an event, and who of the house sees whether the person is free. */
  invited(question: Invited): unknown {
    switch (question.type) {
      case 'inviteToEvent':
        this.#events = this.#events.map((one) => (one.id === question.id ? { ...one, guests: question.guests.map((address) => ({ address, answer: 'waiting' as const })) } : one))
        return
      case 'setFreeBusy': {
        const viewers = this.#freeBusy.viewers.filter((one) => one !== question.person)
        this.#freeBusy = { ...this.#freeBusy, viewers: question.on ? [...viewers, question.person] : viewers }
        return this.#freeBusy
      }
      case 'freeBusy': {
        const at = (hour: number) => new Date(`${question.day}T00:00`).setHours(hour)
        return [
          { from: at(9), to: at(10) },
          { from: at(14), to: at(16) },
        ]
      }
      case 'freeBusyChoices':
        return this.#freeBusy
    }
  }

  calendar(question: Calendars | Extract<CalendarQuestion, { type: 'putEvent' }>): Calendar[] | undefined {
    switch (question.type) {
      case 'addCalendar':
        if (question.calendar.password === 'errada') throw new Refusal('invalid')
        this.calendars = CALENDARS
        this.#events = events()
        break
      case 'removeCalendar':
        this.calendars = without(this.calendars, question.id)
        this.#events = this.#events.filter((one) => one.calendarId !== question.id)
        break
      case 'putEvent':
        this.#put(question.event)
        return
    }
    return this.calendars
  }

  #put({ id, calendar: name, title, start, end, place, notes, remove }: Extract<CalendarQuestion, { type: 'putEvent' }>['event']): void {
    const known = this.#events.find((one) => one.id === id)
    if (remove) {
      this.#events = without(this.#events, id!)
      return
    }
    const source = this.calendars.find((one) => one.name === (name ?? known?.calendar))
    if (!source) throw new Refusal('invalid')
    const whole = start !== undefined && !start.includes('T')
    const startAt = start === undefined ? known!.startAt : new Date(whole ? `${start}T00:00` : start).getTime()
    const next: CalendarEvent = {
      id: id ?? newId(),
      calendarId: source.id,
      calendar: source.name,
      title: title ?? known!.title,
      place: place ?? known?.place,
      notes: notes ?? known?.notes,
      startAt,
      endAt: end === undefined || !end.includes('T') ? startAt + 3_600_000 : new Date(end).getTime(),
      ...(whole && { day: start, until: end ?? start }),
      repeats: false,
      editable: true,
    }
    this.#events = replaced(this.#events, next)
  }

  /** A bot asked for another text writes it, as it would through its tool. Says whether one did. */
  rewrite(said: string): boolean {
    const found = this.#drafts.find((one) => said.includes(one.id))
    if (!found) return false
    this.#drafts = replaced(this.#drafts, { ...found, text: 'Confirmo a presença do Théo no passeio de quinta. Obrigada, Marina', changedAt: found.changedAt + 1 })
    return true
  }

  /** As the workspace tells what has not left yet. */
  leaving(): MailLeaving[] | undefined {
    const now = Date.now()
    this.#held = this.#held.filter((one) => one.until > now)
    const told = this.#held.map((one) => ({ id: one.draft.id, to: one.draft.to, left: one.until - now }))
    return told.length > 0 ? told : undefined
  }

  attach(id: string, name: string, bytes: number): MailDraft {
    const found = this.#drafts.find((one) => one.id === id)
    if (!found) throw new Refusal('missing')
    const next = { ...found, files: [...found.files, { seq: (found.files.at(-1)?.seq ?? 0) + 1, name, bytes }], changedAt: found.changedAt + 1 }
    this.#drafts = replaced(this.#drafts, next)
    return next
  }

  mail(question: MailQuestion): unknown {
    switch (question.type) {
      case 'addMailAccount':
        if (question.account.password === 'errada') throw new Refusal('invalid')
        // A domain that says nothing of where its e-mail is.
        if (question.account.address.endsWith('@nada.exemplo.com')) throw new Refusal('missing')
        this.accounts = ACCOUNTS
        this.#inbox = inbox()
        this.#drafts = drafts()
        this.#awaited = awaited()
        return this.accounts
      case 'removeMailAccount':
        this.accounts = without(this.accounts, question.id)
        this.#inbox = this.#inbox.filter((one) => one.accountId !== question.id)
        this.#drafts = this.#drafts.filter((one) => one.accountId !== question.id)
        return this.accounts
      case 'mailAccounts':
      case 'refreshMail':
        return this.accounts
      case 'mailList': {
        const messages = question.starred ? this.#inbox.filter((one) => one.starred) : question.sent || question.folder ? [] : this.#inbox
        return { messages, failed: [] }
      }
      case 'mailFolders':
        return { unread: this.#inbox.filter((one) => !one.seen).length, starred: this.#inbox.filter((one) => one.starred).length, folders: this.#folders }
      case 'starMail':
        this.#inbox = this.#inbox.map((one) => (one.id === question.id ? { ...one, starred: question.on } : one))
        return
      case 'tryMailRule':
        return this.#inbox.filter((one) => `${one.from.name} ${one.from.address}`.toLowerCase().includes(question.rule.sender.toLowerCase())).length
      case 'saveMailRule': {
        const { sender, word, folder } = question.rule
        if (!this.#folders.some((one) => one.name === folder)) this.#folders = [...this.#folders, { name: folder, count: 0 }]
        this.#rules = [...this.#rules, { id: newId(), sender, word, folder }]
        return this.#rules
      }
      case 'removeMailRule':
        this.#rules = without(this.#rules, question.id)
        return this.#rules
      case 'mailRules':
        return this.#rules
      case 'mailReplies':
        return ['Confirmado, pode contar com a gente.', 'Obrigada pelo aviso. Desta vez não vamos.', 'Posso responder até amanhã?']
      case 'mailMessage': {
        const found = this.#inbox.find((one) => one.id === question.id)
        if (!found) throw new Refusal('missing')
        return found
      }
      case 'mailDrafts':
        return this.#drafts
      case 'putMailDraft':
        return this.#write(question.draft)
      case 'removeMailDraft':
        this.#drafts = without(this.#drafts, question.id)
        return this.#drafts
      case 'sendMailDraft': {
        const sent = this.#drafts.find((one) => one.id === question.id)
        if (sent?.changedAt !== question.changedAt) throw new Refusal('changed')
        this.#drafts = without(this.#drafts, question.id)
        this.#awaited = this.#awaited.filter((one) => one.messageId !== sent.inReplyTo)
        this.#held.push({ draft: sent, until: Date.now() + 10_000 })
        return this.#drafts
      }
      case 'unsendMail': {
        const found = this.#held.find((one) => one.draft.id === question.id)
        if (!found) throw new Refusal('missing')
        this.#held = this.#held.filter((one) => one !== found)
        this.#drafts = [found.draft, ...this.#drafts]
        return this.#drafts
      }
      case 'saveMailIdentity': {
        const { id, signature, other, useOther } = question
        if (other.endsWith('@recusado.exemplo.com')) throw new Refusal('invalid')
        this.accounts = this.accounts.map((one) => (one.id === id ? { ...one, signature, otherAddress: other, useOther } : one))
        return this.accounts
      }
      case 'attachMailFile':
        return this.attach(question.id, 'comprovante.pdf', 96_000)
      case 'removeMailDraftFile': {
        const found = this.#drafts.find((one) => one.id === question.id)
        if (!found) throw new Refusal('missing')
        const next = { ...found, files: found.files.filter((one) => one.seq !== question.seq), changedAt: found.changedAt + 1 }
        this.#drafts = replaced(this.#drafts, next)
        return next
      }
      case 'keepMailFile':
      case 'mailSeen':
        return
      case 'sortMail':
        this.#moved = this.#inbox.filter((one) => question.ids.includes(one.id))
        this.#inbox = this.#inbox.filter((one) => !question.ids.includes(one.id))
        return
      case 'undoMailSort':
        this.#inbox = [...this.#inbox, ...this.#moved].sort((a, b) => b.at - a.at)
        this.#moved = []
        return
      case 'unsubscribeMail':
        this.#inbox = without(this.#inbox, question.id)
        return
      case 'mailAwaited':
        return this.#awaited
      case 'stopAwaitingMail':
        this.#awaited = this.#awaited.filter((one) => one.messageId !== question.messageId)
        return this.#awaited
    }
  }

  #moved: MailMessage[] = []

  #write({ id, account, to, cc, bcc, subject, text, signed, replyTo, follows }: MailDraftInput): MailDraft {
    const known = this.#drafts.find((one) => one.id === id)
    const answered = this.#inbox.find((one) => one.id === replyTo)
    const chased = this.#awaited.find((one) => one.messageId === follows)
    const back = answered ? `${answered.from.name} <${answered.from.address}>` : chased && `${chased.name} <${chased.recipient}>`
    const about = answered?.subject ?? chased?.subject
    const next: MailDraft = {
      id: id ?? newId(),
      accountId: account ?? known?.accountId ?? answered?.accountId ?? chased?.accountId ?? this.accounts[0]!.id,
      to: to ?? known?.to ?? (back ? [back] : []),
      cc: cc ?? known?.cc ?? [],
      bcc: bcc ?? known?.bcc ?? [],
      subject: subject ?? known?.subject ?? (about ? `Re: ${about}` : ''),
      text: text ?? known?.text ?? '',
      answers: known?.answers ?? replyTo,
      inReplyTo: known?.inReplyTo ?? follows,
      agentId: known?.agentId,
      conversationId: known?.conversationId,
      changedAt: (known?.changedAt ?? Date.now()) + 1,
      signed: signed ?? known?.signed ?? true,
      everyone: known?.everyone ?? [],
      files: known?.files ?? [],
    }
    this.#drafts = replaced(this.#drafts, next)
    return next
  }
}
