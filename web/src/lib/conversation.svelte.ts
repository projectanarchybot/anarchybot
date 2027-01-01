import { onNextFrame } from './frames'
import { MarkdownStream } from './markdown'
import type { Unsent } from './kept'
import type { Block } from './markdown-blocks'
import { portion } from './pace'
import type { Activity, Adjustment, AnswerTimes, ApartAnswer, Approval, Attachment, Beside, Call, Card, Changes, Conversation, GroupPage, Meeting, Message, Missed, Picked, Quote, Reaction, Scheduled, Step, Upload } from './protocol'

/** Messages loaded at a time: enough to fill a tall screen, few enough to open at once. */
export const PAGE = 15

/**
 * Messages to a group of the thread, which the browser skips whole when it is out of sight. Few, so
 * that it can be all the browser watches: watching each message costs every frame of a long one. Not
 * fewer: scrolling up then stops the page for longer than 50 ms more often.
 */
export const GROUP = 50

/** The group of what comes after these: the last one until it is full. */
const groupAfter = (messages: { group: number }[]): number => {
  const last = messages.at(-1)?.group ?? 0
  return messages.at(-GROUP)?.group === last ? last + 1 : last
}

const DONE_STAYS_MS = 4000
/** For how long a piece of the answer is still coming into sight. */
const FADE_MS = 250
/** What comes this close together comes into sight as one piece. */
const TOGETHER_MS = 80
/** Text is drawn at most this often, every other frame of most screens: drawing it is what costs. */
const DRAW_EVERY_MS = 30

/** A piece of the answer that just came, by the characters it added. */
export type Piece = { id: number; length: number; at: number }

/** The answers this tab shows whole: the ones it saw being written, and the ones opened here. */
export const whole = new Set<string>()

export class MessageView {
  readonly id: string
  readonly agentId: string | undefined
  readonly routine: string | undefined
  readonly app: string | undefined
  readonly automation: string | undefined
  /** Which person wrote it. */
  readonly by: string | undefined
  /** Of one the person mended, which version this is. */
  readonly versions: Message['versions']
  readonly switched: Message['switched']
  readonly asked: Message['asked']
  readonly news: Message['news']
  /** What a form brought, shown as a card in place of the words. */
  readonly form: Message['form']
  readonly at: number
  readonly quotes: Quote[]
  /** The skills and apps asked for with it. */
  readonly uses: Picked[]
  /** The group of the thread it is drawn in, which it never leaves: it would be drawn anew. */
  group = 0
  /** How long the answer took, once it ended. */
  tookMs = $state<number | undefined>()
  /** What the person wrote, shown as it is. Agents write markdown, shown through `blocks`. */
  plainText = $state('')
  blocks = $state.raw<Block[]>([])
  steps = $state.raw<Step[]>([])
  /** The request on screen. One answered before it was ever shown is only told by its step. */
  approval = $state.raw<Approval | undefined>()
  /** The latest request of this message that is over, said short under it. */
  settled = $state.raw<Approval | undefined>()
  #asked: boolean
  open = $state(false)
  /** Words of the answer are coming: the last thing it did was to write. */
  coming = $state(false)
  /** The newest pieces, the oldest first, so that each comes into sight by itself. */
  fresh = $state.raw<Piece[]>([])
  adjustments = $state.raw<Adjustment[]>([])
  answered = $state.raw<Message['answered']>()
  /** It read something of somebody: what, each asks for apart. */
  sourced = $state(false)
  spent = $state.raw<AnswerTimes>()
  readBy = $state<string | undefined>()
  reactions = $state.raw<Reaction[]>([])
  /** What the answer suggests the person ask next. */
  next = $state<string | undefined>()
  /** What the bot put under its answer for the person to act on. */
  card = $state.raw<Card>()
  /** Of an answer sent on to a group, whose it is and where from. */
  readonly origin: Message['origin']
  /** All of the text so far, as it was written. */
  said: string
  #markdown = new MarkdownStream()
  #arrived = ''
  /** The line being shown, up to where it got. */
  #line = ''
  #pieces = 0
  #drawn = 0
  #hasText: boolean

  constructor(message: Message) {
    this.id = message.id
    this.agentId = message.agentId
    this.routine = message.routine
    this.app = message.app
    this.automation = message.automation
    this.by = message.by
    this.versions = message.versions
    this.switched = message.switched
    this.asked = message.asked
    this.news = message.news
    this.form = message.form
    this.at = message.at
    this.plainText = message.text
    this.said = message.text
    this.quotes = message.quotes ?? []
    this.uses = message.uses ?? []
    this.tookMs = message.tookMs
    this.reactions = message.reactions ?? []
    this.next = message.next
    this.card = message.card
    this.origin = message.origin
    this.steps = message.steps ?? []
    this.approval = message.approval?.answer ? undefined : message.approval
    this.settled = message.approval?.answer ? message.approval : undefined
    this.#asked = message.approval !== undefined
    this.open = message.open ?? false
    this.adjustments = message.adjustments ?? []
    this.answered = message.answered
    this.sourced = message.sourced ?? false
    this.spent = message.spent
    this.readBy = message.readBy
    this.#hasText = message.text !== ''
    this.coming = this.open && this.#hasText && !this.steps.some((step) => step.status === 'running')
    this.#line = lastLine(message.text)
    if (message.agentId) {
      this.#markdown.push(message.text)
      if (!this.open) this.#markdown.close()
      this.#show()
    }
  }

  /** Nothing to show: the answer ended before saying or doing anything. */
  get isEmpty(): boolean {
    return !this.#hasText && this.steps.length === 0 && !this.#asked && this.adjustments.length === 0 && !this.card
  }

  /** Says something else: of a message of the person that waited. */
  reword(text: string): void {
    this.plainText = text
    this.said = text
  }

  write(piece: string): void {
    if (!this.open) return
    this.#hasText ||= piece !== ''
    this.said += piece
    this.#arrived += piece
    this.coming = true
    onNextFrame(this)
  }

  /** Shows one more portion of what arrived, and asks for another frame while some waits. */
  flush(): void {
    if (this.#arrived === '') return
    const now = performance.now()
    if (now - this.#drawn < DRAW_EVERY_MS) return onNextFrame(this)
    this.#drawn = now
    const length = portion(this.#line, this.#arrived)
    const piece = this.#arrived.slice(0, length)
    this.#arrived = this.#arrived.slice(length)
    this.#line = lastLine(this.#line + piece)
    const fading = this.fresh.filter((one) => now - one.at < FADE_MS)
    const last = fading.at(-1)
    if (last && now - last.at < TOGETHER_MS) fading[fading.length - 1] = { ...last, length: last.length + length }
    else fading.push({ id: ++this.#pieces, length, at: now })
    this.fresh = fading
    this.#markdown.push(piece)
    this.#show()
    if (this.#arrived !== '') onNextFrame(this)
  }

  /** The end waits for no pace: all of it is shown. */
  close(): void {
    if (this.#arrived !== '') this.#markdown.push(this.#arrived)
    this.#arrived = ''
    this.fresh = []
    this.#markdown.close()
    this.#show()
    this.open = false
    whole.add(this.id)
  }

  putStep(step: Step): void {
    if (step.status === 'running') this.coming = false
    this.steps = put(this.steps, step)
  }

  putAdjustment(adjustment: Adjustment): void {
    this.adjustments = put(this.adjustments, adjustment)
  }

  /** A request answered while on screen stays for a moment, to show what was decided. */
  putApproval(approval: Approval): void {
    this.#asked = true
    if (!approval.answer || this.approval?.id === approval.id) this.approval = approval
    // Answered with no card of its own on screen, or heard of again, as how it ended.
    else this.settled = approval
  }

  #show(): void {
    this.blocks = [...this.#markdown.settled, ...this.#markdown.tail]
  }
}

function lastLine(text: string): string {
  return text.slice(text.lastIndexOf('\n') + 1)
}

/** The list with this one in the place of what had its id, or at the end. */
const put = <T extends { id: string }>(list: T[], one: T): T[] =>
  list.some((other) => other.id === one.id) ? list.map((other) => (other.id === one.id ? one : other)) : [...list, one]

/** A meeting that began and ended, which has a record. */
export type Held = Meeting & { startedAt: number; endedAt: number }

const isHeld = (meeting: Meeting): meeting is Held =>
  meeting.state === 'ended' && meeting.startedAt !== undefined && meeting.endedAt !== undefined

/** The recording of a call stands where it began, and has nothing said under it to fold. */
const recordingCard = (file: Attachment) =>
  file.recorded ? [{ id: file.id, startedAt: file.recorded.at, endedAt: file.recorded.at - 1, file }] : []

/** A group nobody said anything about yet. */
const UNTOUCHED: GroupPage = { told: '', stopped: [] }

export class ConversationView {
  readonly id: string
  title = $state('')
  agentIds = $state.raw<string[]>([])
  messages = $state.raw<MessageView[]>([])
  hasOlder = $state(false)
  activities = $state.raw<Activity[]>([])
  changes = $state.raw<Changes | undefined>()
  attachments = $state.raw<Attachment[]>([])
  calls = $state.raw<Call[]>([])
  meetings = $state.raw<Meeting[]>([])
  /** There is never more than one marked nor more than one going on. */
  planned = $derived(this.meetings.find((one) => one.state === 'planned'))
  going = $derived(this.meetings.find((one) => one.state === 'going'))
  /** What stands in the thread as a card: the ended calls and meetings, the oldest first. */
  cards = $derived(
    [...this.calls, ...this.meetings.filter(isHeld), ...this.attachments.flatMap(recordingCard)].toSorted((a, b) => a.startedAt - b.startedAt),
  )
  beside = $state.raw<Beside>({})
  /** Files being sent from this tab, and the ones refused until the person has seen why. */
  uploads = $state.raw<Upload[]>([])
  /** What the person was writing, kept while they look at another conversation. */
  draft = $state('')
  /** The pieces the message being written is about. */
  quoting = $state.raw<Quote[]>([])
  /** The skills and apps that go with the message being written, and with no other. */
  using = $state.raw<Picked[]>([])
  /** The ids of the pinned messages. */
  pins = $state.raw<string[]>([])
  /** How many times a vote was answered and the notes added to, for what shows them to ask again. */
  voted = $state(0)
  noted = $state(0)
  /** This person's, who may take away anything said in it. */
  owned = $state<true | undefined>()
  /** The message of the person that is open to be mended. */
  mending = $state<string | undefined>()
  /** The messages that wait behind the bots, in the order they will be read. */
  waiting = $state.raw<string[]>([])
  /** Those of the person among their favourites. */
  favourites = $state.raw<string[]>([])
  /** What the person keeps for later here. */
  scheduled = $state.raw<Scheduled[]>([])
  /** What bots told only this person here. */
  apart = $state.raw<ApartAnswer[]>([])
  /** How the group is, as last read from the server. */
  #page = $state.raw<GroupPage | undefined>()
  /** Present where there is more than one bot, from the moment a second one joins. */
  group = $derived(this.agentIds.length > 1 ? (this.#page ?? UNTOUCHED) : undefined)
  /** What was said while the person was away, until they look or write. */
  missed = $state.raw<Missed | undefined>()
  /** Who read the message the person asked about. */
  readers = $state.raw<{ messageId: string; people: string[] } | undefined>()
  /** What could not be done with a message, until something else is tried. */
  notice = $state<string | undefined>()
  /** The messages that did not go, below the others until the person says what to do with each. */
  failed = $state.raw<Unsent[]>([])
  /** The answer shown as soon as a message goes, until the server says something of it. */
  expected = $state.raw<{ answer: MessageView; after: string } | undefined>()

  constructor(conversation: Conversation) {
    this.id = conversation.id
    this.replace(conversation)
  }

  /** The server's version wins: used when opening and after a gap in the connection. */
  replace(conversation: Conversation): void {
    this.title = conversation.title
    this.agentIds = conversation.agentIds
    // What was here stays in the group it was.
    const before = new Map(this.messages.map((message) => [message.id, message.group]))
    const messages: MessageView[] = []
    for (const one of conversation.messages) {
      const message = new MessageView(one)
      message.group = before.get(one.id) ?? groupAfter(messages)
      messages.push(message)
    }
    this.messages = messages
    for (const { id } of conversation.messages) this.unfail(id)
    this.hasOlder = conversation.hasOlder
    if (this.messages.at(-1)?.id !== this.expected?.after) this.expected = undefined
    this.setActivities(conversation.activities)
    this.changes = conversation.changes
    this.attachments = conversation.attachments ?? []
    this.calls = conversation.calls ?? []
    this.pins = conversation.pins ?? []
    this.owned = conversation.owned
    this.waiting = conversation.waiting ?? []
    this.favourites = conversation.favourites ?? []
    this.scheduled = conversation.scheduled ?? []
    this.apart = conversation.apart ?? []
    this.#page = conversation.group
    this.missed = conversation.missed
    this.meetings = conversation.meetings ?? []
    const { recap, offer, from, trips, modelChanges, serviceOffers } = conversation
    this.beside = { recap, offer, from, trips, modelChanges, serviceOffers }
  }

  /** One that arrived is listed with the attachments, by the server. */
  putUpload(upload: Upload): void {
    const known = this.uploads.some((other) => other.id === upload.id)
    if (upload.done) this.dropUpload(upload.id)
    else this.uploads = known ? this.uploads.map((other) => (other.id === upload.id ? upload : other)) : [...this.uploads, upload]
  }

  dropUpload(id: number): void {
    this.uploads = this.uploads.filter((upload) => upload.id !== id)
  }

  message(id: string): MessageView | undefined {
    // Events are nearly always about the latest messages.
    return this.messages.findLast((message) => message.id === id)
  }

  /** Adds a message unless it is already here: the person's own message appears before the server confirms it, with who it chose to answer. */
  add(message: Message): void {
    if (message.agentId !== undefined) this.expected = undefined
    // It arrived after all, sent from here or from another tab.
    this.unfail(message.id)
    const known = this.message(message.id)
    if (!known) {
      // Where the person stopped is behind them, and what waited is read with this.
      const written = message.agentId === undefined && message.routine === undefined && message.app === undefined && message.form === undefined
      if (written && (this.beside.recap || this.beside.offer)) this.beside = { ...this.beside, recap: undefined, offer: undefined }
      // Who writes again has seen what they missed.
      if (written) this.missed = undefined
      const added = new MessageView(message)
      added.group = groupAfter(this.messages)
      this.messages = [...this.messages, added]
    } else if (message.answered) known.answered = message.answered
  }

  mark(messageId: string, { answered, readBy }: Pick<Message, 'answered' | 'readBy'>): void {
    const message = this.message(messageId)
    if (!message) return
    message.answered = answered
    message.readBy = readBy
    if (answered && answered.agentId !== this.expected?.answer.agentId) this.expected = undefined
  }

  /** Only where it is certain who answers message `after`, and that they begin at once. */
  expect(agentId: string, after: string): void {
    this.expected = { after, answer: new MessageView({ id: 'expected', agentId, at: Date.now(), text: '', open: true }) }
  }

  /** Whether words of an answer of this bot are coming. Undefined without an answer open here. */
  writing(agentId: string): boolean | undefined {
    return this.messages.findLast((message) => message.open && message.agentId === agentId)?.coming
  }

  /** The answer of a bot that has just ended well, whose face still says so. */
  justDone(message: MessageView): boolean {
    return (
      this.activities.some((activity) => activity.agentId === message.agentId && activity.state === 'done') &&
      this.messages.findLast((one) => one.agentId === message.agentId) === message
    )
  }

  close(messageId: string, { next, spent, tookMs }: { next?: string; spent?: AnswerTimes; tookMs?: number } = {}): void {
    const message = this.message(messageId)
    if (!message) return
    message.next = next
    message.spent = spent
    message.tookMs = tookMs
    message.close()
    if (message.isEmpty) this.remove(messageId)
  }

  remove(messageId: string): void {
    this.messages = this.messages.filter((message) => message.id !== messageId)
  }

  unfail(id: string): void {
    if (this.failed.some((one) => one.message.id === id)) this.failed = this.failed.filter((one) => one.message.id !== id)
  }

  addOlder(messages: Message[], hasOlder: boolean): void {
    // Groups of their own, so that no other changes under who reads.
    const first = this.messages[0]?.group ?? 0
    const older = messages.map((message, at) => Object.assign(new MessageView(message), { group: first - Math.ceil((messages.length - at) / GROUP) }))
    this.messages = [...older, ...this.messages]
    this.hasOlder = hasOlder
  }

  /** Forgets what was loaded by scrolling back, so returning here is as fast as the first time. An answer still being written stays, as the server would send it again. */
  trim(keep = PAGE, whole = false): void {
    const writing = this.messages.findIndex((message) => message.open)
    let from = Math.min(this.messages.length - keep, writing < 0 ? Infinity : writing)
    // On screen the groups go whole when they can, so that the one left keeps its shape.
    if (whole && from > 0) {
      const group = this.messages[from]!.group
      const start = this.messages.findIndex((message) => message.group === group)
      if (start > 0 && from - start < GROUP) from = start
    }
    if (from <= 0) return
    this.messages = this.messages.slice(from)
    this.hasOlder = true
  }

  /** `done` is told only once, so it stays for its few seconds even when a later list no longer has it. */
  setActivities(activities: Activity[]): void {
    const listed = new Set(activities.map((activity) => activity.agentId))
    const finished = this.activities.filter((activity) => activity.state === 'done' && !listed.has(activity.agentId))
    this.activities = [...activities, ...finished].sort(byUrgency)
    // It did not begin: it waits its turn, or for something else.
    const agentId = this.expected?.answer.agentId
    if (activities.some((activity) => activity.agentId === agentId && activity.state !== 'working')) this.expected = undefined
    for (const activity of activities) {
      if (activity.state !== 'done') continue
      setTimeout(() => (this.activities = this.activities.filter((other) => other !== activity)), DONE_STAYS_MS)
    }
  }
}

const URGENCY: Record<Activity['state'], number> = {
  working: 0,
  waiting: 1,
  failed: 2,
  limit: 3,
  stopped: 4,
  paused: 5,
  held: 6,
  queued: 7,
  done: 8,
}

function byUrgency(a: Activity, b: Activity): number {
  return URGENCY[a.state] - URGENCY[b.state]
}
