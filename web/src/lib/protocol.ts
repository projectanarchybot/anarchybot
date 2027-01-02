/** What the server and the screen say to each other. The Rust side follows the same contract: change both together. */

import type { ANSWERED_IN } from './answers'
import type { Following } from './pieces'
import type { Language } from './preferences'

export type AgentShape = 'petals' | 'arch' | 'clover' | 'leaf' | 'shield' | 'burst'
export type AgentColor = 'orange' | 'blue' | 'green' | 'violet' | 'pink' | 'yellow'
/** The programs of the two companies, which have accounts. */
export type CliEngine = 'claude' | 'codex'
/** `acp` is any other tool; which one is said by the model, `@id:model`. */
export type Engine = CliEngine | 'acp'

export type Agent = {
  id: string
  name: string
  role: string
  engine: Engine
  model: string
  /** The level it works at with that model. Absent where the model takes none. */
  effort?: string
  shape: AgentShape
  color: AgentColor
  /** It has a browser of its own. */
  browses?: true
  /** Comes with `removed`: it may be brought back. */
  retired?: true
  /** Until when it starts nothing. */
  pausedUntil?: number
  /** This month. */
  spentUsd?: number
  /** Part of `spentUsd` was worked out from tokens. */
  spentEstimated?: true
  limitUsd?: number
  /** Present when it asks others to do a part of its work. */
  team?: Teamwork
  /** When its last turn ended. */
  freeSince?: number
  /** Still signs its old messages, but can no longer be chosen or called. */
  removed?: true
  /** The person talks to it and does not change it. */
  useOnly?: true
}

/** `read` changes nothing, `ask` asks before what cannot be taken back, `act` never asks. */
/** From the one that may do least to the one that may do most. */
export type Autonomy = 'read' | 'careful' | 'ask' | 'act'

/** A kind of thing a bot does for the person. */
export type Area = 'calendar' | 'mail' | 'messages' | 'purchases' | 'files'
/** Only looks, leaves it ready for a yes, or does it and tells afterwards. */
export type Level = 'looks' | 'prepares' | 'does'
/** What a bot may do with a connected app. */
export type Reach = 'reads' | 'changes' | 'all'

/** Only what someone chose of a bot. What is absent is as its level says. */
export type Trust = {
  areas: Partial<Record<Area, Level>>
  /** The only sites it may open. Absent: any. */
  sites?: string[]
  apps: Record<string, Reach>
  /** The tools of each app marked as spending credits, or not. */
  spends?: Record<string, Record<string, boolean>>
}

/** Up to where the person lets a bot pay without asking, in cents of the currency. */
export type PayChoice = {
  currency: string
  eachLimit: number
  dayLimit: number
  /** The only sites. Empty: any. */
  sites: string[]
  /** Whether it may use the card the person keeps. */
  card: boolean
}

/** One payment a bot made without asking. */
export type Receipt = { agentId: string; currency: string; cents: number; left: number; what: string; site: string }

/** A tool of a connected app, with whether it spends credits when nobody marked it. */
export type AppTool = { name: string; spends: boolean }

/** Something the person asked of all the bots, in their words. */
export type Rule = { id: string; text: string }

/** Another server the person goes to from this one: a name and where it is. */
export type KeptServer = { id: string; name: string; address: string }

/** A computer of the account, which is not this one. `seenAt` is when it was last heard of. */
export type AccountServer = { name: string; label: string; address: string; online: boolean; seenAt: number; version?: string }

export type MoveProblem = 'unreachable' | 'older' | 'room' | 'busy' | 'notEmpty' | 'broke'

/** The move of this computer to another, with how much of the file is there. */
export type ServerMove = {
  name: string
  label: string
  phase: 'sending' | 'starting' | 'moved' | 'failed'
  problem?: MoveProblem
  bytes: number
  sent: number
}

/** `listed` is false where the service of the account does not say which computers it has. */
export type AccountServers = { listed: boolean; servers: AccountServer[]; moving?: ServerMove }

export type MoveTarget = { empty: boolean; free: number; bytes: number; problem?: MoveProblem }

export type ServerInvite = { line: string; minutes: number }

/** One thing a bot did, and what can still be done about it. */
export type Deed = {
  id: string
  /** Absent in what a visit of help did. */
  agentId?: string
  at: number
  kind: string
  title: string
  cause?: 'yes' | 'routine' | 'alone'
  back: 'undo' | 'forget' | 'never' | 'undone'
  /** Where a purchase paid alone was made. */
  conversationId?: string
}

/** The form of a new routine or automation, filled from a sentence. */
export type FilledForm =
  | ({ kind: 'routine'; name: string; agentId: string; task: string; when: When } & Pick<RoutinePlan, 'also' | 'missed' | 'remember' | 'perDay' | 'onlyNews'>)
  | { kind: 'automation'; plan: AutomationPlan }

/** Whom an agent may ask to do a part of its work. */
export type Teamwork = {
  delegates: boolean
  /** Whom it may ask. None means anyone of the team. */
  calls: string[]
  /** How long a chain of requests it starts may grow. */
  depth: number
  /** Who answers when the one asked cannot. */
  fallback?: string
}

/** The longest chain of requests from one agent to another. */
export const DEEPEST = 3

/** A part of the work one agent asked another to do, and how it stands. */
export type Handoff = {
  from: string
  to: string
  task: string
  status: RunStatus
  at: number
  conversationId: string
  projectId: string
}

/** Everything the person decides about an agent. */
export type Profile = {
  name: string
  role: string
  instructions: string
  engine: Engine
  model: string
  /** Absent: the folder of the project. */
  folder?: string
  shape: AgentShape
  color: AgentColor
  autonomy: Autonomy
  tools: { files: boolean; commands: boolean; web: boolean; browser: boolean; connectors: string[]; skills: string[]; calendar?: boolean; mail?: boolean }
  limitUsd?: number
  team: Teamwork
  /** The level of effort it was given, by the name its tool calls it. Absent: the one of the model. */
  effort?: string
  /** Who is heard in a call with it. Absent: `eve`. */
  voice?: Voice
}

/** The voices a bot may speak with, all of them that may be: none is made from a copy of anyone. */
export const VOICES = ['eve', 'mary', 'vera', 'charles', 'alba', 'caro_davy', 'peter_yearsley', 'bill_boerst', 'marius', 'javert'] as const
export type Voice = (typeof VOICES)[number]

/** How one person has the voice. */
export type VoiceOwn = {
  /** How long it waits until they finish what they are saying, in a call. */
  wait: 'short' | 'normal' | 'long'
  /** How fast it speaks, in hundredths. */
  speed: number
  /** Whether the answers of the conversation on the screen are read by themselves. */
  reads: boolean
}

/** Paths under the home folder come shortened with `~`. */
export type Project = { id: string; name: string; path: string }

export type Folder = { name: string; path: string; git?: true; projectId?: string }

/** The folders inside `path` whose name begins with what follows its last `/`. */
export type Folders = { path: string; folders: Folder[] }

export type ConversationSummary = {
  id: string
  title: string
  agentIds: string[]
  /** The latest thing that happened, ready to be shown. */
  latest: string
  /** Requests in this conversation waiting for the person. */
  waiting?: number
  /** Absent for a loose one. */
  folderId?: string
  /** When the latest thing happened in it. */
  updatedAt?: number
  /** The first conversation this bot had alone: its main one. */
  first?: true
  /** When the picture of a group was kept. Absent without one. */
  photo?: number
}

/** This month, of everyone. */
/** `estimated`: part of what was used was worked out from tokens. */
export type Spend = { usedUsd: number; limitUsd?: number; estimated?: true }

/**
 * Each may do all of the one before it: only read, give orders to the team, also see to the people
 * and the bots, or decide everything.
 */
/** A guest is let into one group and sees nothing else. */
export type Role = 'guest' | 'viewer' | 'member' | 'admin' | 'owner'

/** Who is at this tab. */
export type Me = { id: string; role: Role }

export type Person = {
  id: string
  /** Empty while the owner has written none. */
  name: string
  role: Role
  /** The role with a name they were given. */
  roleId?: string
  /** Absent while the person is here. */
  seenAt?: number
  /** The title of the conversation the person has on screen. */
  at?: string
}

/** With `places` over one it is a link for several, `used` of which came in. */
export type Invitation = { id: string; label: string; role: Role; endsAt: number; places: number; used: number }

/** A role with a name: a level, whether it says yes to what bots ask and the only bots it talks to. */
export type NamedRole = {
  id: string
  name: string
  role: Role
  answers: boolean
  bots?: string[]
}

/** Who uses a bot besides whose it is. `sets`: the person asking says who does. */
export type BotPeople = {
  owner?: string
  sets: boolean
  audience: 'mine' | 'everybody' | 'chosen'
  people: { id: string; changes: boolean }[]
}

/** Something of one's own that may be divided with the house. */
export type Share = 'shopping' | 'calendar' | 'bills' | 'spending'

export type People = {
  you: string
  people: Person[]
  invitations: Invitation[]
  roles: NamedRole[]
  /** Whether a link works on other computers. */
  public: boolean
  /** Who opened a link that waits for a yes. */
  requests?: JoinRequest[]
}

export type JoinRequest = { id: string; name: string; at: number }

/** One on a task, a person or a bot by `bot`. `returned` counts what came back. */
export type TaskPerson = { who: string; name: string; bot: boolean; leads: boolean; done: boolean; returned: number }

export type DeliveredFile = { id: string; name: string; bytes: number; attachment: boolean }

/** `approved` is absent while it waits. */
export type Delivery = { id: string; who: string; name: string; bot: boolean; text: string; files: DeliveredFile[]; at: number; approved?: boolean; why: string }

export type TaskTeam = {
  people: TaskPerson[]
  deliveries: Delivery[]
  others: TaskPerson[]
  manages: boolean
  checks: boolean
}

export type PersonUse = { id: string; name: string; usedUsd: number; limitUsd?: number; owner: boolean }

/** Saved agents to start a conversation with. Changing it changes no conversation. */
export type Group = { id: string; projectId: string; name: string; agentIds: string[] }

/** A folder of conversations. */
export type ConversationFolder = { id: string; projectId: string; name: string }

export type FlowStep = {
  agentId: string
  task: string
  /** The person is asked before it begins. */
  wait: boolean
}

/** From a step of a flow to a later one, by its position from 0. Where there is more than one,
 * those with `if` are one to choose between, and those without are all taken at once. */
export type Way = { to: number; if?: string }

/** From a step to an earlier one, to be done again with what is wrong, at most `times`. */
export type SendBack = { to: number; times: number }

/** How long a step may take, and what is done when it passes. */
export type Deadline = { minutes: number; then: 'remind' | 'hand' | 'tell' }

/** What is done when a step fails: how many times it is tried again by itself, and whether
 * another bot then takes it over. */
export type OnFail = { retries: number; hand: boolean }

/** A step of a flow. */
export type PathStep = Omit<FlowStep, 'agentId'> & {
  /** Absent for a step of the person. */
  agentId?: string
  title?: string
  /** Absent: on to the step after it, when there is one. Empty: the path ends here. */
  ways?: Way[]
  back?: SendBack
  deadline?: Deadline
}

export type Flow = {
  id: string
  projectId: string
  name: string
  steps: PathStep[]
  onFail?: OnFail
  /** A bot proposed it: it does not run until the person accepts it. */
  proposed?: true
  /** Nothing begins it by itself. By hand it still runs. */
  paused?: true
}

export type RunStep = Omit<PathStep, 'ways'> & {
  ways: Way[]
  /** `lined`: its bot is on another step of the run, and does this one after it. */
  state: 'done' | 'doing' | 'lined' | 'waiting' | 'failed' | 'next' | 'notTaken'
  /** The way the run left it by. */
  taken?: number
  tookMs?: number
  /** When it was done. */
  doneAt?: number
  /** Past its deadline. */
  late?: true
  /** Why the step that failed did. */
  why?: FailureKind
  /** It was already tried again by itself. */
  tried?: true
  /** Another bot that could take over a step that failed or is late. */
  heir?: string
}

/** A run of a flow as its conversation shows it. */
export type FlowRun = {
  id: string
  flowId: string
  conversationId: string
  name: string
  state: 'running' | 'done' | 'stopped' | 'failed'
  /** Where it is, or where it stopped, from 0. */
  step: number
  /** Its step waits for the person. */
  waiting: boolean
  /** The person holds it where it is. */
  paused?: boolean
  steps: RunStep[]
  /** Of the list whose item it is done for: its card is the list's. */
  batch?: string
}

/** An item of a list, as the screens show it. */
export type BatchItem = {
  label: string
  state: 'wait' | 'on' | 'done' | 'off' | 'failed' | 'stopped'
  /** Why it was passed over. */
  why?: string
  conversationId?: string
  /** What is being done for it. */
  step?: string
}

/** A flow being done for each item of a list. `shown`: the first one waits to be seen. */
export type Batch = {
  id: string
  flowId: string
  /** What the list is called. */
  name: string
  state: 'running' | 'shown' | 'done' | 'stopped'
  total: number
  done: number
  passed: number
  failed: number
  itemMs?: number
  costUsd?: number
  atOnce: number
  items: BatchItem[]
}

/** Where the items of a list are read from. */
export type ItemSource =
  | { of: 'table'; id: string }
  | { of: 'list'; kind: string; list: string }
  | { of: 'rows'; name: string; columns: string[]; rows: string[][] }

/** What a list may be read from, and what the flow cost the last time. */
export type FlowSources = {
  tables: { id: string; agentId: string; name: string; rows: number }[]
  lists: KindCount[]
  costUsd?: number
}

/** A flow as one save of it left it. */
export type FlowVersion = {
  number: number
  at: number
  /** The name of who saved it, when it is known. */
  by?: string
  mine: boolean
  name: string
  steps: PathStep[]
  onFail?: OnFail
}

/** How the assistant of a person behaves with them, as they chose it. */
export type Persona = {
  /** What it calls the person. Empty for no name. */
  callsMe: string
  manner: 'direct' | 'close' | 'formal'
  length: 'short' | 'medium' | 'complete'
  /** What it must always have in mind. */
  remember: string
  subjects: string[]
}

/** How a ready bot is kept among the ready things: its face there and the only things it arrives able to do. */
export type Shelf = { shape: AgentShape; color: AgentColor; web: boolean; files: boolean; calendar: boolean; mail: boolean }

/** A bot offered ready to whoever makes one. Its name and job are words of the screen. */
export type ReadyBot = {
  key: 'agenda' | 'money' | 'mail' | 'home' | 'research' | 'study' | 'language' | 'trip' | 'menu' | 'health'
  shape: AgentShape
  color: AgentColor
  shelf?: Shelf
}

/** One bot of a ready team. Its name and job are words of the screen. */
export type TeamBot = { key: string; shape: AgentShape; color: AgentColor; on: boolean }

/** A team offered ready. The first of its bots conducts. */
export type ReadyTeam = {
  key: 'shop' | 'company' | 'course' | 'home' | 'event' | 'content' | 'works'
  icon: string
  color: AgentColor
  bots: TeamBot[]
  /** The keys of the numbers its panel begins with. */
  numbers: string[]
}

/** How the system the person already uses is reached. */
export type Linked = 'app' | 'key' | 'file'

/** A team in the list of conversations: its conversation and what is kept of it. */
export type Team = { conversationId: string; ready?: ReadyTeam['key']; icon: string; color: AgentColor; pageId: string; linked?: Linked }

export type InitialColor = 'pink' | 'blue' | 'violet' | 'green' | 'orange' | 'red'

/** One who is in, as the screens draw them. */
export type Face = { id: string; name: string; color?: InitialColor; photo?: number }

/** How one person has the program. Whoever is not listed has the simple screens. */
export type Mode = {
  personId: string
  advanced: boolean
  /** The one of the team that is their assistant. */
  assistantId?: string
  /** What their assistant calls them. */
  callsMe?: string
  /** They left their first bot for later. */
  later?: true
  /** They tell nobody what they read, and so see nobody's. Said of who is at the tab only. */
  hidesReading?: true
}

/** `done` and `total` are bytes. `fixable`: the button can bring what the system lacks. */
export type OwnBrowser = {
  state: 'toCome' | 'coming' | 'failed' | 'lacks' | 'unmade'
  done?: number
  total?: number
  failed?: 'network' | 'checksum' | 'disk' | 'broken' | 'blocked'
  fixable?: boolean
}

export type Workspace = {
  /** Who is at this tab. Absent for the owner. */
  me?: Me
  /** Somebody is helping on the server, until then. */
  visit?: { until: number }
  /** What to call whoever wrote or answered. Absent while only the owner ever entered. */
  people?: Pick<Person, 'id' | 'name'>[]
  /** How each one who is in is drawn. A guest has names alone. */
  faces?: Face[]
  /** Absent while there is none. */
  project?: Project
  projects: (Project & { conversations: number })[]
  /** What can be chosen for an agent. */
  /**
   * `providers`: the services of models added by the person, whose models run through Codex.
   * `tools`: the other tools that are ready, with the models each says it has.
   */
  /** `offers`: all each tool says of its models, once it said; who only was invited to a group is told none. */
  models: Record<CliEngine, string[]> & { offers?: Record<CliEngine, ModelOffer[]>; providers?: ProviderModels[]; tools?: ProviderModels[]; newBot?: Spare }
  /** The machine of the server has a browser to give to agents. */
  browser?: true
  /** The browser the program downloads, while it is not there to be used. */
  ownBrowser?: OwnBrowser
  /** The server can hear and speak, once its voice is on. Absent where it cannot. */
  voice?: 'off' | 'on'
  /** What a call needs is there. */
  calls?: true
  /** Pictures from outside are loaded without a touch. */
  loadsOutside?: true
  /**
   * Where the preparing of a new server is: 0 while nobody looked whether there is an account of
   * the AI, 1 while one is asked for, 2 at the first bot. Absent once it is over.
   */
  preparing?: number
  /** What the server is called: the name a person chose, or the one of its computer. Never told to a visit. */
  serverName?: string
  /** The name is one a person chose. */
  serverNamed?: true
  /** Every bot is paused: what is sent waits until they are back. */
  botsPaused?: true
  /** For owners: the server is being removed. */
  removal?: Removal
  /** The program is about to start again, at `at`; `update`: as a newer version. */
  restarting?: { at: number; update?: true }
  /** The server was out from `from` to `at`. Without `why` it came back as another version. */
  wasOut?: { from: number; at: number; why?: WhyOut }
  agents: Agent[]
  /** Of everyone who chose something. Absent while nobody did. */
  modes?: Mode[]
  conversations: ConversationSummary[]
  /** How many of them are still to come, asked for a part at a time. */
  rest?: number
  /** When the newest of those may be from. */
  cut?: number
  /** Of every project. Absent while there is none. */
  groups?: Group[]
  /** The teams whose conversation is in the list. */
  teams?: Team[]
  /** Of every project, by name. */
  folders?: ConversationFolder[]
  /** Who has a calendar linked, and who an e-mail account. Absent while nobody does. */
  calendarOf?: string[]
  mailOf?: string[]
  /** Who of them has new e-mail they did not see. */
  mailNew?: string[]
  /** What this person sent and has not left, or did not leave. */
  mailLeaving?: MailLeaving[]
  spend?: Spend
  /** Every request waiting for the person, of all projects. */
  requests: Request[]
  /** The account of the service, for the owner of a program that has one. */
  anywhere?: {
    /** Another one means `places` is to be asked for again. */
    rev: number
    /** This computer is of an account. */
    joined?: boolean
    /** Who came with a ticket and waits to be let in, oldest first. */
    arrivals: Arrival[]
    /** Who got in a moment ago, never the page itself. `at` also tells one from another. */
    gotIn?: { device: string; at: number }
    /** The computer of the account that asks for the copy kept here. */
    copyAsked?: { id: string; label: string; replaces: string }
  }
  /** Another one means the pages are to be asked for again. */
  pagesRev?: number
  /** What one file may weigh. */
  largestFile?: number
  /** Another one means the things are to be asked for again. */
  itemsRev?: number
  /** The same for the files. */
  filesRev?: number
  /** Another one means the events are to be asked for again. */
  calendarRev?: number
  /** Another one means the mail, the drafts and what waits are to be asked for again. */
  mailRev?: number
  /** Another one means the routines are to be asked for again. */
  routinesRev?: number
  /** The same for the tables of the bots. */
  tablesRev?: number
  /** The same for the automations. */
  automationsRev?: number
  /** The same for the flows. */
  flowsRev?: number
  /** The runs the conversations of the project show. */
  runs?: FlowRun[]
  /** The lists this person is doing with a flow of the project. */
  batches?: Batch[]
  /** Another one means the memory is to be asked for again. */
  memoryRev?: number
  /** Another one means the settings are to be asked for again. */
  connectorsRev?: number
  /** The same for the skills, and how many of their suggestions wait for the person. */
  skillsRev?: number
  skillProposals?: number
  /** How many proposals wait for the person. */
  proposals?: number
  /** Agents working right now, in any conversation. */
  live: { conversationId: string; activity: Activity }[]
}

export type StepKind = 'read' | 'search' | 'edit' | 'command' | 'web' | 'tool' | 'ask' | 'press' | 'fill' | 'handover' | 'step' | 'adjust' | 'plan' | 'signIn' | 'pay' | 'details' | 'location' | 'confirm' | 'password' | 'certificate'

/** What is being done, or asked to be done, to what: a file, a command, an address or a tool. The words are the screen's. */
export type Doing = { kind: StepKind; target: string }

export type Step = Doing & {
  id: string
  status: 'running' | 'done' | 'failed' | 'refused'
  tookMs?: number
  added?: number
  removed?: number
}

/** `turn` holds until the request it answers ends. */
export type Answer = 'once' | 'always' | 'turn' | 'refuse'

/** A message with the words searched for, and the piece of it around them. */
export type Found = {
  conversationId: string
  projectId: string
  title: string
  messageId: string
  /** Absent when the person wrote it. */
  agentId?: string
  /** Which person wrote it. Absent for the owner. */
  by?: string
  at: number
  before: string
  match: string
  after: string
}

/** What one agent did and spent in a month. */
export type AgentUsage = {
  agentId: string
  turns: number
  tookMs: number
  spentUsd: number
  /** Part of `spentUsd` was worked out from tokens. */
  estimated?: true
  /** Some of it ran on a model whose cost is not known, which `spentUsd` leaves out. */
  unpriced?: true
  limitUsd?: number
}

/** What a person asked of their own bots in the year it is where they are. */
export type MyYear = {
  year: number
  /** The requests of each day, from the first of January. */
  days: number[]
  /** Days in a row with a request, up to today or, while today has none, up to yesterday. */
  streak: number
  /** Whether there ever was a request: what tells a new account from a year just begun. */
  ever: boolean
  /** The bots asked in the year, the most asked first. */
  bots: { agentId: string; requests: number; spentUsd: number }[]
}

/** A month where the person is. */
export type MonthUsage = {
  spentUsd: number
  estimated?: true
  limitUsd?: number
  /** What was spent in each day. */
  days: number[]
  /** The part of all input that had been sent before. Absent when no engine told it. */
  cachedShare?: number
  agents: AgentUsage[]
  /** Where the use went, the one that spent most first. */
  sources: SourceUsage[]
}

/** What one kind of asking took: `unattended` is routines and automations, `team` is bots that asked each other. */
export type SourceUsage = {
  source: 'conversation' | 'unattended' | 'team'
  turns: number
  spentUsd: number
  estimated?: true
}

/** A usage window of an account. What is absent is unknown. */
export type LimitWindow = {
  /** What it limits, when it is not all of the account. */
  name?: string
  minutes?: number
  usedPercent?: number
  resetsAt?: number
  seenAt: number
  /** An estimate of when it would be all used, told only when that is before it renews. */
  runsOutAt?: number
}

/** How one account, or one service of models, stands with its usage limits. */
export type AccountLimit = {
  id: string
  /** Absent for a service of models. */
  engine?: CliEngine
  /** Empty while the person has given it none. */
  name: string
  /** Where a service of models answers, which tells whose it is. */
  address?: string
  plan?: string
  inUse: boolean
  /** It came with the server. */
  included?: true
  windows: LimitWindow[]
  /** The last question was not answered: what is shown was seen before it. */
  stale?: true
  keyEnd?: string
  /** This month, for one that works with a key and whose cost is known. */
  spentUsd?: number
  estimated?: true
} & ({ state: 'fine' | 'signedOut' | 'unknown' } | { state: 'limited'; until?: number })

/** What answers when the provider of the first one fails. */
export type Spare = { engine: Engine; model: string }

/** A request for permission. */
export type Approval = Doing & {
  id: string
  command?: string
  /** Why, in the words of the agent. */
  reason?: string
  expiresAt: number
  /** Absent while it waits. */
  answer?: Answer | 'expired'
  /** Who answered. Absent for the owner. */
  by?: string
  /** What an `adjust` request would change. */
  change?: Proposed
  /** Asked every time, so "always" is not offered. */
  eachTime?: true
  /** Of a use that spends: what its app says it costs, empty when it does not say. */
  cost?: string
  /** A call for a proof of being human: the browser is opened already in the hands of the person. */
  proof?: true
  /** What the bot said in other words, each time the person did not understand it. */
  explained?: string[]
  /** How much care a yes takes: absent, it may be given with others; `hold`, only by holding the button. */
  weight?: 'alone' | 'hold'
  /** What the person wrote with their no. */
  why?: string
  /** Whether what was allowed worked, once it ended. */
  worked?: boolean
  origin?: RequestOrigin
  /** A serious one while a chat is tied to the server: there is a code to show for it. */
  coded?: true
}

/** What a request came from: a routine or a flow running by itself, or whoever asked. */
export type RequestOrigin = { from: 'routine' | 'flow'; name: string } | { from: 'person'; person: string; at: number }

/** One thing that goes without asking. `since` and `uses` are absent where they were not counted. */
export type Leave = { key: string; agentId: string; since?: number; uses?: number } & (
  | { kind: 'yes'; what: string }
  | { kind: 'alone' }
  | { kind: 'area'; area: Area }
  | { kind: 'app'; name: string }
  | { kind: 'spends'; name: string; tool: string }
  | { kind: 'pays'; eachLimit: number; dayLimit: number; currency: string }
  | { kind: 'site'; site: string }
)

/** How long what is asked waits, in milliseconds, and the e-mail about a long wait. */
export type RequestWaits = { lasts: number; mail: boolean; mailAccount: boolean }

export type ShownCode = { code: string; expiresAt: number }

/** A request, with where it was made. */
export type Request = {
  conversationId: string
  projectId: string
  title: string
  messageId: string
  agentId: string
  at: number
  approval: Approval
}

export type AnsweredRequest = Request & { answeredAt: number }

/** What the first screen shows beyond the workspace, of the project of the tab. */
export type Home = {
  /** What the person's assistant calls them. Empty for no name. */
  callsMe: string
  /** The conversations where a bot last finished, the latest first. */
  /** `files` where that bot changed files in it. */
  ready: { conversationId: string; title: string; agentId: string; at: number; files?: true }[]
  /** The routines next in line, the soonest first. */
  coming: { agentId: string; name: string; at: number }[]
  /** Present while the question about keeping the routines on waits: after `days` with nobody there. */
  away?: { days: number; routines: number; pausesAt: number }
  /** What the main bot offers to help with. */
  help?: HelpOffer
  /** A linked app that waits for the person to sign in again. */
  stopped?: StoppedApp
  /** What makes their week a good one. */
  week?: WeekNumber[]
  /** The card of the first steps, while the person has it. */
  firstSteps?: FirstSteps
}

/** What a person has done so far, whoever did it and wherever. */
export type FirstSteps = {
  /** The bot they first asked something that was answered. */
  asked?: string
  photo: boolean
  routine: boolean
  called: boolean
}

/** What happened in one month for one person. `tasks` and `noted` are their things done and kept. */
export type Month = { bots: number; answers: number; tasks: number; routines: number; noted: number }

/** One thing offered, with one button. */
export type HelpOffer = { id: string; agentId: string; title: string; detail: string; button: string }
export type StoppedApp = { key: string; app: 'mail' | 'calendar'; name: string; at: number }
/** `done` is absent while there is nothing to count by. Money is in cents of `currency`. */
export type WeekNumber = { label: string; done?: number; of: number; currency?: string }
/** How much the main bot looks for the person. */
export type Often = 'calm' | 'normal' | 'active'
export type OfferTopic = 'deadlines' | 'replies' | 'next' | 'ideas'
export type Offering = {
  on: boolean
  reach: Often
  /** The subjects accepted. Absent leaves them as they were. */
  topics?: OfferTopic[]
  /** The last ones were ignored, so half as many are made. */
  halved?: boolean
}

/** A piece an answer was read from, as the one looking may see it now. */
export type AnswerSource = {
  kind: 'document' | 'mail' | 'conversation' | 'thing' | 'event' | 'page' | 'note'
  /** What it points to. */
  id: string
  title: string
  /** `YYYY-MM-DD`, when the piece has a date. */
  day?: string
  /** Of a thing: its kind and list, which say where it lives. */
  itemKind?: string
  list?: string
  /** It was deleted after. */
  gone?: boolean
  /** Of a note: what the one looking may do with it is done to this. */
  fact?: Fact
}

export type Message = {
  id: string
  /** Absent when the person wrote it. */
  agentId?: string
  /** Unix time in milliseconds. */
  at: number
  text: string
  /** Who wrote it, when it was one of the people and not the owner. */
  by?: string
  /** Of a message the person mended: the version on screen, counted from 1, and how many are kept. */
  versions?: { at: number; of: number }
  steps?: Step[]
  /** What a watch brought, told by this answer. */
  news?: News
  approval?: Approval
  adjustments?: Adjustment[]
  /** The answer read something of somebody, asked for with the `sources` question. */
  sourced?: boolean
  /** Still being written. */
  open?: boolean
  /** Who the server chose to answer a message that named nobody. */
  answered?: Chosen
  /** Who read it in the middle of an answer. */
  readBy?: string
  /** The name of the routine that wrote it in the place of the person. */
  routine?: string
  /** The name of the other app that asked for it. */
  app?: string
  /** The name of the automation whose event it tells. */
  automation?: string
  /** What a form opened by a link brought: the answers, shown as a card. */
  form?: ArrivedForm
  switched?: Switched
  /** Set on an answer a teammate asked for. `insteadOf` is who was asked and could not answer. */
  asked?: { agentId: string; task: string; insteadOf?: string }
  /** The pieces of earlier messages it is about. */
  quotes?: Quote[]
  /** The signs people gave it. */
  reactions?: Reaction[]
  /** What it suggests the person ask next. */
  next?: string
  /** Where the time of an answer that ended went. */
  spent?: AnswerTimes
  /** The skills and apps asked for with it. */
  uses?: Picked[]
  /** How long the answer took, once it ended. */
  tookMs?: number
  /** What the bot put under its answer for the person to act on. */
  card?: Card
  /** Of an answer sent on to a group: whose it is and where it was written. */
  origin?: { bot: string; title: string }
}

/** An idea that waits for a go-ahead, next steps to tick or a text ready to be sent. */
export type Card = {
  proposal?: true
  steps?: string[]
  ready?: { title: string; text: string }
  widget?: OfferedWidget
  paid?: Receipt[]
  /** A vote under the message, asked for as whoever reads it sees it. */
  vote?: string
  /** Whose browser the picture of how the page ended is of, who alone may ask for it. */
  page?: string
  /** What the program saw that shows something is done. */
  proof?: Proof
  /** The request was split in rows, which are under this answer. */
  split?: true
  /** Who answered is not in the group, and was asked this once. */
  once?: true
}

/** A widget of the first screen of the phone a bot proposes: only the app of the phone shows it. */
export type OfferedWidget = { kind: 'parcel' | 'bill' | 'tasks' | 'habit' | 'medicine' | 'shopping' | 'menu'; title: string; text: string }

/** A vote as one person is told it. `names` are of the others, and none in a secret one. */
export type Tally = {
  id: string
  question: string
  choices: { text: string; votes: number; mine: boolean; names: string[] }[]
  several: boolean
  secret: boolean
  endsAt: number
  closed: boolean
}

/** What bots take up of a long conversation, and the messages it stands for. */
export type Summary = { text: string; messages: number }

/** `paper`, `before` and `after` are attachments of the conversation. */
export type Proof = { checks?: string[]; unchecked?: true; again?: true; paper?: string; before?: string; after?: string }

/** One thing of a request split in several: a task of the board. */
export type SplitRow = {
  id: string
  title: string
  agentId?: string
  stage: Stage
  /** Why it was left undone: `stopped`, or why its answer failed. */
  reason?: string
  /** What only the person can say. */
  asks?: string
  /** How its bot ended it. */
  said?: string
  conversationId?: string
}

/** A message kept to be sent at an hour. With `failed`, no bot could answer it then. */
export type Scheduled = { id: string; conversationId: string; text: string; at: number; failed: boolean }

/** What a person does with what of theirs waits behind a bot that is working. */
export type QueueChange = { kind: 'order'; ids: string[] } | { kind: 'text'; id: string; text: string } | { kind: 'drop'; id: string }

/** What narrows a search: `who` is `me` or the id of a bot. */
export type SearchFilters = { who?: string; since?: number; kind?: 'image' | 'document' | 'link'; favourites?: true; files?: true }

/** A skill, an app or another conversation picked for one message. It gives the bot nothing the person does not see already. */
export type Picked = {
  kind: 'skill' | 'app' | 'conversation'
  /** Of an app: `calendar`, `mail` or the id of a connected one. Of a conversation, its id. */
  id: string
  /** As the person saw it. The server says it. */
  name?: string
}

/** Milliseconds: in line, opening what answers, thinking until the first word, using tools and writing. */
export type AnswerTimes = { waited: number; opened: number; thought: number; tools: number; wrote: number }

export type Quote = { messageId: string; piece: string }
/** The signs a message can be given. */
export const SIGNS = ['👍', '🎉', '😂', '🤔', '👎'] as const
export type Sign = (typeof SIGNS)[number]
/** `by` is absent for the owner. */
export type Reaction = { by?: string; sign: Sign }
/** A line that says a piece went to a side subject (`left`) or came back. It sits under `after`. */
/** From `at` on the bot of this conversation answers with `model`. */
export type ModelChange = { agentId: string; model: string; at: number }
export type Trip = { kind: 'left' | 'back'; conversationId: string; title: string; at: number; after?: string; summary?: string }
/** What a page says of itself. */
export type LinkCard = { title: string; description: string }

/** `last` was asked last, `role` is who the words call for, `only` is alone in the conversation. */
/** The answer is the first of another account than the one before, whose session does not go along. */
export type Switched = { account: string; why: 'limit' | 'changed' | 'spare' | 'back' | 'little' }

export type Chosen = { agentId: string; why: 'last' | 'role' | 'only' }

export type FailureKind = 'signedOut' | 'quotaExceeded' | 'overloaded' | 'contextFull' | 'serverStopped' | 'silent' | 'unasked' | 'off' | 'overtime' | 'repeating' | 'other'

/** What one agent is doing in a conversation. An agent with nothing to show has no activity. */
export type Activity = { agentId: string } & (
  /** `writing`: some of the answer was already written. */
  | { state: 'working'; since: number; step?: Doing; writing?: true }
  | { state: 'queued'; position: number; afterAgentId?: string }
  /** The person paused the bot. */
  | { state: 'held'; until: number }
  | { state: 'waiting'; since: number; messageId: string; approval: Doing }
  | { state: 'done'; tookMs: number }
  | { state: 'stopped' }
  /** A usage limit was reached, or with `down` the service is, and it goes on by itself at `until`. */
  | { state: 'paused'; until: number; down?: true; kept?: true }
  /** `message` is technical, shown only when the kind says nothing. */
  | { state: 'failed'; kind: FailureKind; message: string; resetsAt?: number }
  /** The amounts are not told to who only looks. */
  | { state: 'limit'; usedUsd?: number; limitUsd?: number; of: 'agent' | 'all' | 'you'; estimated?: true; day?: true }
)

export type DiffLine = { number: number; kind: 'same' | 'added' | 'removed'; text: string }

export type FileChange = {
  path: string
  /** What it was called before, when it was renamed. */
  from?: string
  added: number
  removed: number
  deleted?: true
  /** Binary or too big: named, and not opened. */
  opaque?: true
  lines: DiffLine[]
}

export type Changes = {
  agentId: string
  branch: string
  files: FileChange[]
  testsPassed?: number
  reviews?: { agentId: string; text: string }[]
  /** The message holding the request to send these changes, while it waits. */
  approvalMessageId?: string
}

export type Attachment = {
  id: string
  name: string
  bytes: number
  kind: 'image' | 'text' | 'other'
  /** What was understood of a recording. */
  heard?: string
  /** The message that is this recording written down. */
  saidIn?: string
  /** The message it went with. */
  messageId?: string
  /** Of the recording of a call: the bot called and since when. What was said is in `heard`. */
  recorded?: { agentId: string; at: number }
  /** Of a PDF. */
  pages?: number
  /** Of a file a bot made: the answer it is under, what is in it and where it came from. */
  made?: { message: string; detail: string; sources: { url: string; title: string }[] }
}

/** What every server lets in; the one in front may let in more, which it says in the workspace. */
export const LARGEST_FILE = 25 * 1024 * 1024

/** A file on its way to the server, as this tab sees it. */
export type Upload = {
  id: number
  name: string
  bytes: number
  sent: number
  refusal?: Reason
  done?: true
  stoppable?: true
  /** The connection fell on the way. */
  dropped?: true
  /** Sends it again, going on from what arrived where the file goes in pieces. */
  again?: () => void
}

/** Where the person stopped, told when they come back after days. */
export type Recap = { text: string; at: number; /** The last message it covers: what follows is new. */ after: string }
/** A place of a conversation one can jump to. */
export type Topic = { messageId: string; at: number; text: string }

/** A service a bot put under an answer, for the person to link. */
export type ServiceOffer = { messageId: string; agentId: string; service: string }

/** What a long conversation has beside its messages. */
export type Beside = {
  recap?: Recap
  /** The message that waits for the person to say whether it is of another subject. */
  offer?: string
  /** The conversation this one was separated from. */
  from?: { id: string; title: string }
  trips?: Trip[]
  modelChanges?: ModelChange[]
  /** The services offered to this person, waiting to be linked. */
  serviceOffers?: ServiceOffer[]
}

export type Conversation = Beside & {
  id: string
  title: string
  agentIds: string[]
  /** Only the latest messages. `hasOlder` says whether there are more before them. */
  messages: Message[]
  hasOlder: boolean
  activities: Activity[]
  changes?: Changes
  attachments?: Attachment[]
  /** The ended calls, the oldest first. */
  calls?: Call[]
  /** The ids of the pinned messages. */
  pins?: string[]
  /** Made for this person, who may take away anything in it. Never said to the owner of the server. */
  owned?: true
  /** The one marked or going on, and the ended ones, the oldest first. */
  meetings?: Meeting[]
  /** The messages that wait behind the bots, in the order they will be read. */
  waiting?: string[]
  /** Those of the person among their favourites. */
  favourites?: string[]
  /** What the person keeps for later here. */
  scheduled?: Scheduled[]
  /** What bots told only the person here. */
  apart?: ApartAnswer[]
  /** Present where there is more than one bot. */
  group?: GroupPage
  /** What the person missed, offered for a while after they are back. */
  missed?: Missed
}

/** How one group is: what its bots are told, who writes there, its picture and its stopped bots. */
export type GroupPage = {
  told: string
  /** Absent while everybody writes. */
  writers?: string[]
  stopped: string[]
  /** When its picture was kept. Absent without one. */
  photo?: number
}

/** Something a bot told only the person in a group: nobody else sees it. */
export type ApartAnswer = {
  /** The id it takes as a message when the person shows it to all. */
  id: string
  agentId: string
  /** The message it came after. Absent once that one is gone. */
  after?: string
  at: number
  text: string
}

/** How much was said in a group while the person was away. */
export type Missed = { count: number; since: number }

/** One line of what was missed, which leads to its message. */
export type MissedLine = {
  kind: 'decided' | 'waits' | 'changed'
  text: string
  messageId: string
  who?: string
}

/** One who is away. */
export type StandIn = {
  person: string
  /** Who was asked to answer for them. */
  delegate?: string
  accepted: boolean
  since: number
  until: number
  routines: boolean
}

/** All of being away that concerns one person. */
export type Away = {
  /** Their own, also once over, until they have seen what was answered for them. */
  mine?: StandIn
  answered: AnsweredRequest[]
  /** Those who ask the person to answer for them. */
  asking: StandIn[]
  /** Those the person answers for now, with what waits. */
  standing: (StandIn & { waiting: Request[] })[]
  /** Who could be asked to answer for the person. */
  helpers: string[]
}

/** A call that ended, as its conversation shows it. */
export type Call = {
  id: string
  agentId: string
  startedAt: number
  endedAt: number
  /** Absent when too little was said for one. */
  summary?: string
  /** The titles of what was made during it. */
  arranged?: string[]
}

export type MeetingState = 'planned' | 'going' | 'ended'
export type Every = 'once' | 'week' | 'day'

export type MeetingBot = {
  agentId: string
  /** It prepared what it is going to say. */
  ready: boolean
  /** It did not answer in its turn, or was not ready in time. */
  missed: boolean
  /** The first task of theirs that is open. */
  task?: string
}

export type MeetingTopic = {
  id: number
  title: string
  agentId?: string
  minutes: number
  state: 'done' | 'now' | 'next'
  /** Of what was agreed the time before. */
  recap: boolean
}

export type MeetingPoint = {
  id: string
  /** `open`: something only the person can decide. */
  kind: 'decided' | 'task' | 'open'
  text: string
  agentId?: string
  /** The name of the person from outside it was given to. */
  person?: string
  /** `YYYY-MM-DD`. */
  due?: string
  topic: string
  options?: string[]
  /** The switch of a task. */
  kept: boolean
  confirmed: boolean
}

/** A meeting of the bots of a group, marked, going on or ended. */
export type Meeting = {
  id: string
  conversationId: string
  title: string
  /** The bot that conducts it and writes what was said. */
  chair: string
  state: MeetingState
  byVoice: boolean
  /** Began by the clock, without the person. */
  alone: boolean
  /** Taken by a person of a meeting of people, not held by bots. */
  noted: boolean
  toBoard: boolean
  every: Every
  /** Monday is 1. */
  weekday: number
  /** `HH:MM`, empty when no hour was set. */
  at: string
  zone: string
  turnLimit?: number
  turns: number
  /** A question to the person waits for their answer. */
  asking: boolean
  bots: MeetingBot[]
  topics: MeetingTopic[]
  points: MeetingPoint[]
  /** Who asked to speak. */
  hands: string[]
  speaker?: string
  /** Put on the screen by the latest who showed something. */
  shown?: BlockBody[]
  /** What was said last to close it. */
  summary?: string
  firstMessage?: string
  lastMessage?: string
  startedAt?: number
  endedAt?: number
  /** When the clock begins it. */
  nextAt?: number
  /** Another one ended in this conversation before. */
  previous: boolean
  /** About how many requests it takes. */
  requests: number
}

/** What the person changes of a meeting that is marked. A topic without `id` is new. */
export type MeetingEdit = Pick<Meeting, 'toBoard' | 'every' | 'weekday' | 'at' | 'turnLimit'> & {
  /** Who sits in it, the chair among them. */
  bots: string[]
  topics: { id?: number; title: string; agentId?: string; minutes: number }[]
}

export type ListenKind = 'summary' | 'news' | 'minutes' | 'later' | 'words'
export type Listening = {
  voice: boolean
  groups: { kind: ListenKind; at: number; pieces: { id: string; title: string; agentId?: string }[] }[]
}

export type CallState = 'calling' | 'listening' | 'thinking' | 'speaking' | 'asking' | 'onHold'
export type CallEnd = 'hungUp' | 'silence' | 'tooLong' | 'lost' | 'gone'

/** What the server tells of the call of this tab. Its sound comes apart, in binary frames. */
export type CallNews = { type: 'call'; callId: string } & (
  | { news: 'state'; state: CallState }
  | { news: 'heard'; text: string; done: boolean }
  /** The sentence whose sound follows, numbered through the call. */
  | { news: 'sentence'; number: number; text: string }
  /** What of the answer is for reading, as markdown, all of it so far. */
  | { news: 'shown'; markdown: string }
  | { news: 'hush' }
  | { news: 'endingSoon'; minutes: number }
  /** The call went on to another device, and this line is closed. */
  | { news: 'moved' }
  | { news: 'ended'; why: CallEnd }
  /** Recording for `ms` so far; without it, not recording. */
  | { news: 'recording'; ms?: number }
  | { news: 'notRecorded' }
  /** The bot used its browser in this call. */
  | { news: 'site' }
  /** Who was brought into the call, and who speaks. */
  | { news: 'cast'; speaker: string; guests: CallGuest[] }
)

/** A bot brought into the call of another. `heardFrom`: how long into the call, in milliseconds. */
export type CallGuest = { agentId: string; heardFrom: number }

/** The calls of whoever the tab is: one that rings for them, and the one they are on anywhere. */
export type Phone = {
  ringing?: { id: string; agentId: string; conversationId: string }
  /** `phone`: the device it is on is a phone. */
  ongoing?: { id: string; agentId: string; conversationId: string; since: number; phone: boolean }
}

/** What takes the frames of the call of this tab. */
export type CallListener = { news(news: CallNews): void; sound(samples: ArrayBuffer): void }

/** The first byte of a binary frame says what the rest is. */
export const MICROPHONE_FRAME = 1
export const SPEECH_FRAME = 2
/** What the person shows, a JPEG; nothing after it ends the showing. */
export const PICTURE_FRAME = 3

/** The messages right before the ones the screen has. */
export type VoiceStatus = {
  /** What is downloaded, and what each part weighs. */
  parts: { kind: 'hearing' | 'speaking' | 'live' | 'english'; bytes: number; there: boolean }[]
} & (
  | { state: 'off'; failed?: VoiceFailure }
  | { state: 'installing'; done: number; total: number }
  | { state: 'on' }
  | { state: 'unable'; why: 'platform' | 'processor' | 'memory' }
)

export type VoiceFailure = 'disk' | 'network' | 'checksum' | 'off' | 'broken'

/** Where a recording is kept, and the message it is, once written down. Without it, it is only written down. */
export type Keep = {
  conversationId: string
  messageId?: string
  /** Of the sound of a video: the second it begins at, so that what is written down says when. */
  from?: number
}

/** What is played: a message spoken, or a recording kept. */
export type Sound = { messageId: string; language: Language; piece?: string } | { fileId: string; language: Language } | { voice: Voice; language: Language } | { attachmentId: string }

export type Older = { messages: Message[]; hasOlder: boolean }

/** `days`: 1 is Monday, 7 is Sunday. A `monthDay` past the end of a month is its last day. */
export type When =
  /** `also` are its other times of the day, `HH:MM`, later than `at`. */
  | { kind: 'clock'; days: number[]; at: string; monthDay?: number; also?: string[] }
  /** With `from` and `to`, `HH:MM`, only between them, on the `days` a window begins on; none, every day. */
  | { kind: 'every'; minutes: number; from?: string; to?: string; days?: number[] }
  | { kind: 'call' }

/** What a block of a page holds. Never markup, a style nor an address. */
export type BlockBody =
  | { kind: 'text'; title?: string; text: string }
  | { kind: 'table'; title?: string; columns: string[]; rows: string[][] }
  | { kind: 'chart'; title: string; unit?: string; points: [string, number][] }
  | { kind: 'numbers'; items: { label: string; value: string; note?: string; tone?: 'good' | 'attention' | 'urgent' }[] }
  | { kind: 'checklist'; title?: string; items: { text: string; done: boolean }[] }
  /** Something that left what is usual, with what its bot needs from the person. */
  | { kind: 'alert'; title: string; text: string; bot?: string; label?: string; ask?: string }
  | { kind: 'dates'; title: string; items: { day: string; title: string; note?: string; bot?: string }[] }
  | { kind: 'progress'; title: string; items: { label: string; done: number; of: number }[] }
  /** `at` is `HH:MM`, for when it is asked every day. */
  | { kind: 'button'; label: string; does: string; ask: string; question?: string; minutes?: number; at?: string }
  /** `data` in place of `file` in the copy of a link, which has no other way to a picture. */
  | { kind: 'image'; file?: string; data?: string; alt: string }

export type Block = { id: number; body: BlockBody }

/** A page a bot keeps for a person. */
export type LivePage = {
  id: string
  title: string
  icon: string
  agentId: string
  conversationId?: string
  version: number
  changedAt: number
  /** Among the pages, and not only shown in a conversation. */
  kept: boolean
  everybody: boolean
  /** Of who asked for it, who alone changes it. */
  mine: boolean
  blocks: Block[]
  link?: { until: number; password: boolean }
  /** Whether people of other machines reach the program, so that a link can be made. */
  linkable: boolean
}

export type LivePageLine = Pick<LivePage, 'id' | 'title' | 'icon' | 'agentId' | 'changedAt' | 'mine'>

/** Something a bot made: a page it keeps or a file it created. */
export type Made = { id: string; kind: 'page' | 'text' | 'photo'; title: string; at: number; icon?: string; conversationId?: string }

export type LivePageQuestion =
  | { type: 'livePages' }
  | { type: 'livePage' | 'keepPage' | 'restorePage' | 'removePage' | 'unlinkPage'; id: string }
  | { type: 'madeBy'; agentId: string }
  | { type: 'tickPage'; id: string; block: number; item: number; done: boolean }
  | { type: 'sharePage'; id: string; everybody: boolean }
  /** `password` absent keeps the one there is, and empty takes it off. */
  | { type: 'linkPage'; id: string; password?: string; days: number }

/** What a routine learned to do without its bot. */
export type RoutineLearned = {
  state: 'trial' | 'active' | 'left' | 'undone'
  /** The latest comparisons of the trial, the oldest first. */
  checks: { at: number; same: boolean }[]
  free: number
  called: number
  /** `YYYY-MM` of `monthFree`. */
  month: string
  monthFree: number
  /** What one run with the bot cost, on average. */
  costUsd?: number
  /** When the bot is compared with it again. */
  checkAt?: number
  /** The person was not yet told that it learned. */
  notice: boolean
  /** What it reads is a page of the web. */
  page: boolean
}

/** What the person decides about a routine. */
export type RoutinePlan = {
  id: string
  name: string
  agentId: string
  /** The flow it runs, with the task as what is asked of it. */
  flowId?: string
  task: string
  on: boolean
  when: When
  /** The time zone the times of the clock are in. */
  zone: string
  /** Always in one conversation, or a new one each time. */
  where: 'same' | 'new'
  /** The last day it runs, `YYYY-MM-DD`. */
  until?: string
  /** A run with nothing new to tell leaves no message. */
  onlyNews?: boolean
  /** The bot calls the person when a run has something to tell. */
  ring?: boolean
  /** When it does not hold, no turn begins. */
  check?: { when: WaitCondition; of: string }
  /** Looks, remembers what it saw and only tells what changed. A page or a price goes with `check`. */
  watch?: Watch
  /** Without one, its runs are of the model of the bot. */
  model?: ModelOfRoutine
  /** The most a run may take, in minutes; an hour without one. */
  maxMinutes?: number
  /** The other bots that do it too, each in a conversation of its own. */
  also?: string[]
  /** What is done with a run lost while the server was off; without one, made if under six hours old. */
  missed?: 'always' | 'recent' | 'skip'
  /** Its bots are told what they said the last time, to tell only what changed. */
  remember?: boolean
  /** The most runs a day it makes by itself. */
  perDay?: number
  /** What a time of the clock does when the run before has not ended; without one, it waits. */
  overlap?: 'skip' | 'together'
}

export type ModelOfRoutine = { engine: Engine; model: string; effort?: string }

export type Price = { cents: number; currency: string }

export type Watch = {
  kind: 'price' | 'page' | 'news'
  /** Words of the page near what matters. */
  lookFor?: string
  /** Of a price: told only under this. */
  below?: Price
  /** How a sentence about it begins: "A passagem". */
  subject?: string
  /** What tells it apart, in a few words. */
  detail?: string
}

/** What a watch knows, from its last look. */
export type WatchState = {
  price?: Price
  looked?: number
  changed?: number
  /** Why the last look saw nothing. */
  trouble?: 'refused' | 'gone' | 'unanswered' | 'missing'
}

/** What a watch brought, under the answer that tells of it. */
export type News = {
  routineId: string
  name: string
  watch: Watch
  address: string
  before?: Price
  after?: Price
  beforeAt: number
}

/** What can be awaited, or checked before a routine runs. */
export type WaitCondition = 'item_done' | 'conversation_ended' | 'file_exists' | 'file_changed' | 'page_answers' | 'page_changed'

/** What a bot is still to come back to. Without `when`, it returns at `until`. */
export type Wait = {
  id: string
  conversationId: string
  agentId: string
  when?: WaitCondition
  of?: string
  note: string
  until: number
  createdAt: number
}

export type RunStatus = 'queued' | 'running' | 'waiting' | 'done' | 'stopped' | 'paused' | 'failed' | 'limit'

/** A `quiet` one found nothing to tell, and its messages are gone. */
export type Run = { at: number; status: RunStatus; tookMs?: number; spentUsd?: number; conversationId: string; messageId: string; quiet?: true; /** Whose, of a routine of several bots. */ agentId?: string }

export type Routine = RoutinePlan & {
  learned?: RoutineLearned
  projectId: string
  conversationId?: string
  next?: number
  /** Why it turned itself off. */
  off?: 'agent' | 'folder' | 'flow' | 'retired' | 'access'
  /** Of a watch that looked at least once. */
  state?: WatchState
  /** The latest first. */
  runs: Run[]
  /** Its flow waits, and nothing of it begins by itself. */
  flowPaused?: true
  /** The latest time a run of it was skipped. */
  skippedAt?: number
  /** That one was skipped for the run before still going, not for the runs of a day. */
  skippedBusy?: true
}

/** A folder of the person, with the ids of what it holds, in their order. */
export type ListFolder = { id: string; name: string; items: string[] }

export type FolderChange =
  | { do: 'save'; id: string; name: string }
  | { do: 'remove'; id: string }
  | { do: 'move'; id: string; before?: string }
  | { do: 'file'; item: string; folder?: string; before?: string }

/** What a day of the calendar holds. */
export type RoutineDay = { date: string; agentIds: string[] }

/** A run of the chosen day, or one still to come, which has no `status`. */
export type RoutineEntry = {
  kind: 'routine' | 'automation'
  id: string
  name: string
  agentId: string
  at: number
  status?: RunStatus | 'pending' | 'skipped' | 'joined'
  tookMs?: number
  /** The first line of what it answered. */
  gave?: string
  conversationId?: string
  quiet?: true
  /** Too many times on the day to list: this is the first of them. */
  repeats?: true
}

export type RoutineAgenda = { days: RoutineDay[]; entries: RoutineEntry[] }

export type CallOutcome = 'ran' | 'repeated' | 'noProof' | 'wrongSecret' | 'off' | 'busy' | 'skipped' | 'flowPaused' | 'full' | 'held'

/** One call to the address of a routine; `delivery` is the id its caller gave it. */
export type RoutineCall = { at: number; outcome: CallOutcome; delivery?: string }

/** What an automation asks to be so. A sentence is judged by the first bot, a comparison by the server. */
export type Condition =
  | { kind: 'sentence'; text: string }
  | { kind: 'compare'; field: string; op: 'is' | 'has' | 'over' | 'under'; value: string }

export type AutomationEvent =
  | 'item_made'
  | 'item_done'
  | 'item_due'
  | 'item_late'
  | 'file_arrived'
  | 'bot_done'
  | 'bot_failed'
  | 'bot_waits'
  | 'quiet'
  | 'event_soon'
  | 'event_changed'
  | 'mail_arrived'
  | 'call'
  | 'telegram'
  | 'page_changed'
  | 'price_under'
  | 'spent_over'
  | 'meeting_ended'
  | 'place'
  | 'notice_arrived'

/** How long what comes is waited for, to run once with all of it. `day` is until the day ends. */
export type Gather = 'tenMinutes' | 'hour' | 'day'

/** A notice of an app of an Android phone; `key` is the same each time the phone sends the same one. */
export type PhoneNotice = { key: string; app: string; title: string; text: string; at: number }

/** One as its person sees it, in the days it is kept; `itemId` while what it became is there. */
export type KeptPhoneNotice = { id: number; app: string; title: string; text: string; at: number; became?: string; itemId?: string }

/** The day by which something has to happen: of a week, 1 is Monday; without `hour`, the end of it. */
export type Missing = { every: 'week' | 'month'; day: number; hour?: number }

/** What the person decides about an automation: when this happens, bots do that. */
export type AutomationPlan = {
  id: string
  name: string
  event: AutomationEvent
  /**
   * What the event must carry: `kind` and `list` of a thing, `type` of a file, `bot` by id,
   * `calendar` by name, `account` of e-mail by name, a part of `from` and of `subject`, `after`, in hours for a late thing and in minutes for a bot that waits,
   * and `before`, in minutes for an event about to start; `watch` by id, `under` which price, `over` which amount spent, `place` by name and whether
   * it was `moved` to (`arrived`) or from (`left`); a part of the `app` of a notice of the phone and the `words` it says.
   */
  with?: Partial<
    Record<'kind' | 'list' | 'type' | 'bot' | 'calendar' | 'account' | 'from' | 'subject' | 'after' | 'before' | 'watch' | 'under' | 'over' | 'place' | 'moved' | 'app' | 'words', string>
  >
  onlyIf?: Condition
  /** With it, the run is for what did not happen. */
  missing?: Missing
  gather?: Gather
  steps: FlowStep[]
  /** `always` asks before any change, `outside` only before what leaves. */
  ask: 'always' | 'outside' | 'never'
  on: boolean
}

export type AutomationRun = {
  /** Its number, by which it is taken back. */
  seq: number
  /** When the person took it back. */
  undoneAt?: number
  at: number
  state: 'pending' | 'running' | 'waiting' | 'done' | 'failed' | 'stopped' | 'skipped'
  /** Absent for one that was not so, and once its conversation is removed. */
  conversationId?: string
  /** Why one that failed did. */
  reason?: FailureKind
}

export type Automation = AutomationPlan & {
  projectId: string
  /** A bot proposed it and it waits to be turned on. */
  proposed?: true
  /** The name of the routine that turns off when this one is turned on. */
  replaces?: string
  /** Why it turned itself off. */
  off?: 'agent' | 'folder' | 'often' | 'access'
  /** Where it was proposed. */
  conversationId?: string
  times: number
  lastAt?: number
  /** The latest first. */
  runs: AutomationRun[]
}

export type SkillIcon = 'flask' | 'rocket' | 'palette' | 'book' | 'sparkle' | 'terminal' | 'globe' | 'shield'

/** A skill of the team as the list shows it. */
export type SkillCard = {
  id: string
  name: string
  /** One line that says what it is for. */
  about: string
  icon: SkillIcon
  color: AgentColor
  version: number
  /** How many times an agent read it. */
  uses: number
  usedAt?: number
  agentIds: string[]
}

/** `agentId` is who wrote the version; absent when the person did. */
export type Skill = SkillCard & { text: string; files: SkillFile[]; agentId?: string; at: number }

/** A file a skill goes with. */
export type SkillFile = { id: string; name: string; bytes: number }

/** What was asked that a skill answered, to try a change of it with. */
export type SkillExample = {
  id: string
  /** How what was asked begins. */
  title: string
  request: string
  /** Absent for one that was written and not taken from a conversation. */
  conversationId?: string
  at: number
}

/** `costUsd` is absent when the price of the model is not known. */
export type ProofCost = { examples: number; costUsd?: number }

/** What one example gave with the skill as it is and as suggested. */
export type Proved = { title: string; request: string; before: string; after: string }

export type SkillVersion = Pick<Skill, 'version' | 'name' | 'about' | 'text' | 'agentId' | 'at'>

/** A new skill, or a change of one, that an agent suggests. */
export type SkillProposal = {
  id: string
  agentId: string
  at: number
  /** The skill it changes; absent for a new one. */
  skillId?: string
  name: string
  about: string
  text: string
  reason: string
  /** The skill changed after this was written. */
  stale?: true
}

export type Skills = { skills: SkillCard[]; proposals: SkillProposal[] }

/** `version` is the one it was written from, 0 for a new skill. */
export type SkillDraft = Pick<Skill, 'id' | 'name' | 'about' | 'text' | 'icon' | 'color' | 'version' | 'agentIds'> & {
  /** The ids of its files from now on. Absent: those it has. */
  files?: string[]
}

/** Why a skill found in a folder cannot be brought. */
export type ImportProblem = 'outside' | 'tooBig' | 'notText' | 'incomplete' | 'unreadable'

export type FoundSkill = {
  /** Its folder, relative to the one asked for; empty for that one. */
  folder: string
  name: string
  about: string
  text: string
  /** The folder itself, to ask for its files by. */
  at: string
  /** The files that come with it, by name. */
  files: string[]
  /** How many other files and folders it has, which are left out. */
  ignored: number
  problem?: ImportProblem
}

/** A page of the memory of a project, as the tree names it. `folder` is empty at the root. */
export type PageListing = { id: string; folder: string; title: string }

export type MemoryPage = PageListing & {
  text: string
  /** Grows with each change. */
  version: number
  /** Who changed it last. Absent: the person. */
  agentId?: string
  at: number
  /** The conversation it came from. */
  conversation?: { id: string; title: string }
  /** It came from something that was taken away since. */
  sourceTaken?: true
  /** The pages that mention it. */
  mentions: { id: string; title: string }[]
}

export type PageVersion = Pick<MemoryPage, 'version' | 'folder' | 'title' | 'text' | 'agentId' | 'at'>

/** What an agent wants to keep: a page when it has a title, a note of its own when not. */
export type Proposal = {
  id: string
  agentId: string
  at: number
  /** The page it changes. */
  pageId?: string
  folder: string
  title?: string
  text: string
  /** What a note is about, and where it came from. */
  subject?: FactSubject
  origin?: Learned
  /** The page changed after this was written from it. */
  stale?: true
}

/** The pages of the project, who keeps notes, and what waits for the person. */
export type Memory = { pages: PageListing[]; notes: { agentId: string; count: number }[]; proposals: Proposal[] }

export type Note = { id: string; text: string; at: number }

export type FactSubject = 'family' | 'way' | 'home' | 'work' | 'health' | 'money' | 'other'
export type Learned = 'told' | 'correction' | 'calendar' | 'document' | 'guess' | 'imported'

/** A sentence the bots know about the person. */
export type Fact = {
  id: string
  agentId: string
  text: string
  subject: FactSubject
  origin: Learned
  /** The person said or accepted it. Otherwise a bot only supposed it. */
  confirmed: boolean
  pinned: boolean
  /** Every bot is told of it, not only the one that kept it. */
  everyone: boolean
  /** Everybody's, not of the person alone. */
  shared: boolean
  archived: boolean
  at: number
  /** The last day it holds, `YYYY-MM-DD`, for one that ends. */
  until?: string
  /** When it was last found, confirmed or changed. */
  usedAt: number
  conversation?: { id: string; title: string }
  /** It came from something that was taken away since. */
  sourceTaken?: true
  /** What it said before its latest change. */
  former?: Former
}

/** Characters of what is pinned that may go in what every bot is told. The server holds to the same. */
export const PIN_ROOM = 600

/** The file of a document the person keeps, served at `/documents/{itemId}`. */
export type KeptFile = { itemId: string; name: string; extension: string; kind: Attachment['kind']; bytes: number }

/** A file as the app of the files lists it: one of a conversation, or a document. */
export type FileEntry = {
  id: string
  /** As it was given, with its ending. */
  name: string
  extension: string
  kind: Attachment['kind']
  bytes: number
  /** When it was last changed, or given. */
  at: number
  pages?: number
  /** Absent for a document. */
  conversationId?: string
  /** The bot that made or changed it, or the one of its conversation. */
  agentId?: string
  made: boolean
  changedBy?: { person?: string; agent?: string }
  folder?: string
  /** The shared and common folders it is in, as others keep it. */
  shared?: string[]
  favourite?: boolean
  /** When the person last opened it. */
  openedAt?: number
}

export type FileFolder = {
  id: string
  name: string
  parent?: string
  count: number
  /** Whose it is, when another shares it. */
  of?: string
  /** The project whose bots all put and take in it. */
  common?: string
  favourite?: boolean
  openedAt?: number
}

/** A file, or a folder of the app of files. */
export type FileThing = { id: string; folder: boolean }

/** One person, or one bot, a file or a folder is shared with. */
export type FileShare = { person?: string; agent?: string; changes: boolean }

export type HousePerson = { id: string; name: string; role: Role; roleName?: string }

/** Who sees and who changes a thing. */
export type FileSharing = {
  name: string
  /** Absent when it is of everybody. */
  owner?: string
  /** Whether whoever asks says who else sees it. */
  sets: boolean
  /** All of them for who sets it, and their own line for anyone else. */
  entries: FileShare[]
  /** The folder it is in, when someone sees it and not the folder. */
  widerThan?: string
  house: HousePerson[]
}

/** Whether a link can be made here, and the one there is. */
export type FileLinkState = { linkable: boolean; link?: SentLink }

/** A link to a file or a folder, for who has no account. */
export type SentLink = {
  link: string
  /** Absent for one that does not end. */
  until?: number
  password: boolean
  opened: number
  openedAt?: number
}

/** `total` counts every file the person sees, whatever was asked. */
export type FileList = { folders: FileFolder[]; total: number; files: FileEntry[] }

export type ShelfChange = { seq: number; at: number; person?: string; agent?: string; tab: number; cell?: string; before: string; after: string }

export type SheetCell = { shown: string; typed?: string; number?: boolean }

/** The rows of a tab that were asked for, and what surrounds them. */
export type SheetView = {
  id: string
  name: string
  tabs: string[]
  tab: number
  total: number
  from: number
  /** In pixels, one for each column. */
  widths: number[]
  merges: { row: number; column: number; rows: number; columns: number }[]
  rows: SheetCell[][]
  changed?: ShelfChange
  /** The next change is saved as a copy. */
  copies: boolean
}

/** `id` is another file when the change went to a copy, and `over` what someone else had written there. */
export type CellSaved = { id: string; copy: boolean; over?: string }

/** A text as it is now. `version` is what a save is made over. */
export type TextFile = {
  id: string
  name: string
  /** Of a text that has to be approved, the approved version. */
  text: string
  version: number
  merged: boolean
  history: ShelfChange[]
  approval?: DocumentApproval
  /** How far down the person was reading, from 0 to 1. */
  place?: number
}

/** A document a person approves. A change after their yes waits for another. */
export type DocumentApproval = {
  waits: boolean
  /** The number of the version that waits, or else of the approved one. */
  version: number
  /** Whether it is for who looks to say yes. */
  mine: boolean
  /** The text that waits, for who may change or approve it. */
  pending?: string
  by?: { person?: string; agent?: string }
  /** What was asked to be changed. */
  note?: string
}

export type Slide = {
  title: string
  lines: { text: string; item: boolean }[]
  /** Without an `id`, there is no such picture for who looks. */
  picture?: { name: string; id?: string; inConversation?: boolean }
  notes?: string[]
}

export type SlidesView = { id: string; name: string; version: number; slides: Slide[]; approval?: DocumentApproval }

export type BoardTone = 'amber' | 'pink' | 'blue' | 'green' | 'violet' | 'orange' | 'plain'

/** One thing on a board. `points` are pairs counted from `x` and `y`. */
export type BoardPiece = {
  id: string
  kind: 'note' | 'box' | 'line' | 'draw' | 'picture'
  x: number
  y: number
  w?: number
  h?: number
  tone: BoardTone
  text?: string
  points?: number[]
  picture?: string
}

/** A board, or what of it changed since the version asked from. */
export type BoardView = {
  id: string
  name: string
  version: number
  /** `pieces` is all of the board, and whatever is not in it is gone. */
  full: boolean
  pieces: BoardPiece[]
  removed: string[]
  /** The others who have it open, where their pointers are, and the bots that just drew. */
  here: { person?: string; agent?: string; x: number; y: number }[]
  writable: boolean
  pictures: { id: string; inConversation: boolean }[]
}

export type FilesQuestion =
  | { type: 'files'; folder?: string; search?: string }
  | { type: 'putFileFolder'; id: string; name: string; parent?: string }
  | { type: 'removeFileFolder'; id: string }
  | { type: 'moveFile'; fileId: string; folderId?: string }
  | { type: 'sheet'; fileId: string; tab: number; from: number; count: number; comma: boolean }
  /** `seen` is what the cell showed when the person began. */
  | { type: 'setCell'; fileId: string; tab: number; row: number; column: number; value: string; seen?: string; comma: boolean }
  | { type: 'undoCell'; fileId: string; comma: boolean }
  | { type: 'fileText'; fileId: string }
  | { type: 'saveText'; fileId: string; text: string; base: number }
  | { type: 'restoreText'; fileId: string; seq: number }
  | { type: 'fileChanges'; fileId: string }
  | { type: 'askApproval'; fileId: string }
  /** `seq` is the version that was read. */
  | { type: 'approveFile'; fileId: string; seq: number }
  | { type: 'askAdjustment'; fileId: string; note: string }
  | { type: 'dropApproval'; fileId: string }
  | { type: 'keepPlace'; fileId: string; place: number }
  | { type: 'fileSlides'; fileId: string; waiting?: boolean }
  | { type: 'fileBoard'; fileId: string; since?: number; at?: [number, number] }
  | { type: 'changeBoard'; fileId: string; put?: BoardPiece[]; removed?: string[] }
  | { type: 'makeCommonFolder'; projectId: string }
  | { type: 'takeFromCommon'; fileId: string; folderId: string }
  | ({ type: 'markFile'; favourite: boolean } & FileThing)
  | ({ type: 'openedFile' } & FileThing)
  | ({ type: 'fileAccess' } & FileThing)
  | ({ type: 'setFileAccess'; entries: FileShare[] } & FileThing)
  | ({ type: 'fileLink' } & FileThing)
  /** `days` of zero does not end; absent leaves what there is, as `password` does, where empty takes it off. */
  | ({ type: 'linkFile'; days?: number; password?: string } & FileThing)
  | ({ type: 'unlinkFile' } & FileThing)

/** What a sentence was, and between when. */
export type Former = { text: string; since: number; until: number }

/** One side of a finding. Without a `noteId` it is a sentence of the instructions of a bot. */
export type FindingSide = { text: string; noteId?: string; agentId?: string; origin?: Learned; at?: number }

/** Two sentences that say the same, or the opposite. */
export type Finding = {
  id: string
  kind: 'repeated' | 'clash'
  one: FindingSide
  other: FindingSide
  /** One sentence in the place of both, when they say the same. */
  suggestion: string
}

/** How often the memory of a person is tidied. */
export type TidyEvery = 'never' | 'week' | 'month'
export type Findings = { list: Finding[]; every: TidyEvery }

/** A page with the words searched for, and the piece of it around them. */
export type PageFound = { id: string; title: string; before: string; match: string; after: string }

/** `public`: services outside the computer of the server can reach it. */
export type Routines = { list: Routine[]; public: boolean; folders?: ListFolder[] }
export type Automations = {
  list: Automation[]
  public: boolean
  folders?: ListFolder[]
  /** The pages and prices the person watches. */
  watches: { id: string; name: string; kind: 'price' | 'page' | 'news' }[]
  /** The places the person marked. Without any, nothing is set off by one. */
  places: { id: string; name: string }[]
}

/** What a plan would have done with the events of the last 30 days. */
export type AutomationPast = {
  total: number
  would: number
  /** What a bot would have had to judge. */
  maybe: number
  /** From when this is known, for what is only kept while somebody listens. */
  since?: number
  /** The latest first. */
  entries: { at: number; title: string; verdict: 'would' | 'maybe' | 'no' }[]
}

/** One thing a run did, and whether it comes back. */
export type RunEntry = {
  id: string
  /** As in what the bots did. */
  kind: string
  title: string
  itemKind?: string
  list?: string
  amount?: Price
  back: Deed['back'] | 'changed'
}

/** A run that ended, and all it did. */
export type RunBack = { seq: number; undoneAt?: number; entries: RunEntry[] }

export type CalendarKind = 'ics' | 'caldav'

/** A calendar a person linked. Only the host of its address is told. */
export type Calendar = { id: string; kind: CalendarKind; name: string; host: string; account?: string; error?: 'offline' | 'refused' | 'unreadable' }

/** An account of a calendar server takes a user and a password of its own. */
export type NewCalendar = { kind: CalendarKind; address: string; name?: string; user?: string; password?: string }

/** One time of an event of a calendar. One of whole days has `day` and `until`. */
export type CalendarEvent = {
  id: string
  calendarId: string
  calendar: string
  title: string
  place?: string
  notes?: string
  startAt: number
  endAt: number
  day?: string
  until?: string
  repeats: boolean
  editable: boolean
  /** Who was invited from here, and what each one answered by e-mail. */
  guests?: Guest[]
}

export type Guest = { address: string; answer: 'waiting' | 'yes' | 'no' | 'maybe' }

/** A stretch of time taken, and nothing of by what. */
export type Busy = { from: number; to: number }

/** Who is told whether the person is free, and who tells them. Ids of people. */
export type FreeBusyChoices = { viewers: string[]; open: string[] }

/** An event as it is written: what is left out stays as it was. */
export type EventInput = {
  /** Of one there is. */
  id?: string
  /** The name of the calendar of a new one. */
  calendar?: string
  title?: string
  /** `YYYY-MM-DD` for a whole day, or `YYYY-MM-DDTHH:MM`. */
  start?: string
  /** The last day, or the hour it ends. */
  end?: string
  place?: string
  notes?: string
  remove?: boolean
}

/** What a page of a day, a week or a month shows. */
export type Agenda = { items: Item[]; events: CalendarEvent[] }

/** Each of these that changes the calendars is answered with them as they stand after it. */
export type CalendarQuestion =
  | { type: 'calendars' }
  | { type: 'addCalendar'; calendar: NewCalendar }
  | { type: 'removeCalendar'; id: string }
  | { type: 'refreshCalendars' }
  /** Makes, changes or removes an event of a calendar that can be written. */
  | { type: 'putEvent'; event: EventInput }
  /** The days from `from` to `to`, both included, as `YYYY-MM-DD`. */
  | { type: 'agenda'; from: string; to: string }
  /** Invites people to an event and sends them the invitation by e-mail. */
  | { type: 'inviteToEvent'; id: string; guests: string[] }
  | { type: 'freeBusyChoices' }
  | { type: 'setFreeBusy'; person: string; on: boolean }
  /** What another person has taken on `day`, when they let the asker know. */
  | { type: 'freeBusy'; person: string; day: string }
  /** Another address for a phone to subscribe to the things with a date. Told once. */
  | { type: 'newCalendarFeed' }
  | { type: 'endCalendarFeed' }

/** An e-mail account a person linked. */
export type MailAccount = {
  id: string
  name: string
  address: string
  signature: string
  /** Another address of the person, accepted by the server, and whether it sends from that one. */
  otherAddress: string
  useOther: boolean
  error?: 'offline' | 'refused' | 'unreadable'
}

export type MailServer = { host: string; port: number }

/** The password is the one of an app. The servers of the common providers are known. */
export type NewMailAccount = { address: string; password: string; name?: string; user?: string; imap?: MailServer; smtp?: MailServer }

export type MailContact = { name: string; address: string }

/** One message of a list. `unsubscribe`: its list can be left with one press. */
export type MailHead = {
  id: string
  accountId: string
  account: string
  from: MailContact
  subject: string
  at: number
  seen: boolean
  newsletter: boolean
  unsubscribe: boolean
  starred: boolean
}

/** A folder the person made on the server of the mail, and how many messages it holds. */
export type MailFolder = { name: string; count: number }

/** What the folders hold, of one account or all. `unread` is of the inbox. */
export type MailFolders = { unread: number; starred: number; folders: MailFolder[] }

/** A rule that separates what arrives: who it is from and what it says, and where it goes. */
export type MailRule = { id: string; sender: string; word: string; folder: string }

/** `arrived`: also move what already came in the days the rule is tried on. */
export type MailRuleInput = { sender: string; word: string; folder: string; arrived?: boolean }

/** `failed` names the accounts that did not answer. */
export type MailList = { messages: MailHead[]; failed: string[] }

/** A file that came with a message, asked of the e-mail server only when opened or kept. */
export type MailFile = { part: string; name: string; bytes: number; program: boolean }

/** The text is plain; nothing it links to is ever fetched. `cut`: it goes on. `original`: it can be seen as it was made. */
export type MailMessage = MailHead & { to: string[]; cc: string[]; text: string; cut: boolean; files: MailFile[]; original: boolean }

export type MailDraftFile = { seq: number; name: string; bytes: number }

/** What was sent and has not left: `left` milliseconds in which it may be stopped. Or why it did not leave. */
export type MailLeaving = { id: string; to: string[]; left?: number; failed?: 'offline' | 'refused' | 'unsure' }

/** A message being written. It goes to no server before the person sends it. */
export type MailDraft = {
  id: string
  accountId: string
  to: string[]
  cc: string[]
  bcc: string[]
  subject: string
  text: string
  inReplyTo?: string
  /** The id of the message it answers. */
  answers?: string
  /** The bot that wrote it, and the conversation where it did. */
  agentId?: string
  conversationId?: string
  changedAt: number
  /** Whether the signature of the account goes at the end. */
  signed: boolean
  /** Who else had the message it answers, without the person. */
  everyone: string[]
  files: MailDraftFile[]
}

/** What is left out stays as it was. `replyTo` is the id of the message answered. */
export type MailDraftInput = {
  id?: string
  account?: string
  to?: string[]
  cc?: string[]
  bcc?: string[]
  subject?: string
  text?: string
  replyTo?: string
  /** The `messageId` of one sent that nobody answered, which this one chases. */
  follows?: string
  signed?: boolean
}

/** A message sent that nobody answered yet. */
export type MailAwaited = { accountId: string; messageId: string; recipient: string; name?: string; subject: string; sentAt: number; chaseAt: number }

export type MailQuestion =
  | { type: 'mailAccounts' }
  | { type: 'addMailAccount'; account: NewMailAccount }
  | { type: 'removeMailAccount'; id: string }
  | { type: 'refreshMail' }
  | { type: 'mailList'; account?: string; sent?: boolean; unread?: boolean; folder?: string; starred?: boolean }
  | { type: 'mailFolders'; account?: string }
  | { type: 'starMail'; id: string; on: boolean }
  /** Each command that changes the rules is answered with them as they stand after it. */
  | { type: 'mailRules' }
  /** How many of the last days a rule would take. */
  | { type: 'tryMailRule'; rule: MailRuleInput }
  | { type: 'saveMailRule'; rule: MailRuleInput }
  | { type: 'removeMailRule'; id: string }
  /** Three short answers to a message, to choose from. */
  | { type: 'mailReplies'; id: string }
  | { type: 'mailMessage'; id: string }
  | { type: 'mailDrafts' }
  | { type: 'putMailDraft'; draft: MailDraftInput }
  | { type: 'removeMailDraft'; id: string }
  /** `changedAt` of the draft as seen: one changed since is not sent. */
  | { type: 'sendMailDraft'; id: string; changedAt: number; chaseDays?: number }
  /** `to` is `archive` or the name of a folder. */
  | { type: 'sortMail'; ids: string[]; to: string }
  | { type: 'undoMailSort' }
  | { type: 'unsubscribeMail'; id: string }
  | { type: 'mailAwaited' }
  | { type: 'stopAwaitingMail'; accountId: string; messageId: string }
  | { type: 'unsendMail'; id: string }
  | { type: 'saveMailIdentity'; id: string; signature: string; other: string; useOther: boolean }
  | { type: 'attachMailFile'; id: string; fileId: string }
  | { type: 'removeMailDraftFile'; id: string; seq: number }
  | { type: 'keepMailFile'; id: string; part: string; folderId?: string }
  | { type: 'mailSeen' }

/** Told once. */
export type CallAddress = { url: string; secret: string }

/** How a browser stands at the door of the account, as `GET /session` says it there, and of which computer. */
export type AccountStanding = {
  door: 'account'
  arrival: 'none' | 'waiting' | 'refused'
  computer: string
  site: string
  /** Where on the site who waits asks for the e-mail, while the computer takes it. */
  sure?: string
}

/** The same at an address of the server itself. */
export type HomeStanding = {
  door: 'home'
  /** The server is in an account. */
  joined: boolean
  /** This browser is on the computer of the server. */
  here: boolean
  /** Where that account is entered, once the site has answered the server. */
  site?: string
}

export type Door = AccountStanding | HomeStanding

/** `expired` says this browser was in before. */
export type Link =
  /** `renew`: the server is another one than this page came from, of this version when it says it. */
  | { state: 'online'; renew?: string }
  | { state: 'offline'; retryAt: number } | { state: 'signedOut'; expired: boolean; door?: Door; waiting?: true }

/** Why the server refused. The screen writes the words. */
export type Reason = 'missing' | 'taken' | 'folder' | 'notInstalled' | 'notSignedIn' | 'offline' | 'invalid' | 'busy' | 'server' | 'tooBig' | 'full' | 'noSession' | 'noSpace' | 'changed' | 'noRoom' | 'masked' | 'wrongCode' | 'tooManyTries' | 'terminalOff' | 'manyTerminals' | 'previewOff' | 'notListening' | 'ownPort' | 'limit' | 'role' | 'unread' | 'paused' | 'notCopied' | 'unknown'

export class Refusal extends Error {
  readonly reason: Reason
  /** What the person can tell someone who looks at the record of the server. */
  readonly code?: string

  constructor(reason: Reason, message: string = reason, code?: string) {
    super(message)
    this.reason = reason
    this.code = code
  }
}

/** A message the server did not take, given back so that nothing typed is lost. */
export type Refused = { type: 'refused'; command: 'create' | 'send' | 'steer' | 'stopAndSend'; conversationId: string; message: NewMessage; reason: Reason }

export type EngineInfo = {
  engine: CliEngine
  installed: boolean
  version?: string
  account?: AccountInfo['account']
  /** The last characters of the key in use. */
  keyEnd?: string
  /** Its program is there and does not open. */
  broken?: true
}

/** How signing an account in goes. */
export type AccountEntry = {
  id: string
  /** `acp` for another tool, whose id is the tool's. */
  engine: Engine
  /** The page of the maker where the person signs in. */
  address?: string
  /** What the person types on that page, of Codex and of another tool. */
  code?: string
  /** The page shows a code the person brings back here. */
  takesCode?: true
  /** The page already has the code, by its address. */
  codeCarried?: true
  /** Where the person turns on what their account refused. */
  setting?: string
  step: 'starting' | 'waiting' | 'checking' | 'done' | 'failed'
  failure?: 'code' | 'expired' | 'refused' | 'network' | 'missing' | 'old' | 'other'
}

/**
 * Signing an account in from the app. All but `accountStop` are answered with how it goes, or with
 * nothing when the server keeps none for that account.
 */
export type EntryQuestion =
  | { type: 'accountEnter' | 'accountEntry' | 'accountStop'; id: string }
  /** The code the page showed. */
  | { type: 'accountCode'; id: string; code: string }

/** One of the accounts of a tool. Only one of each tool is in use. */
export type AccountInfo = {
  id: string
  engine: CliEngine
  /** Empty while the person has given it none. */
  name: string
  chosen?: true
  /** `included` came with the server, and is neither changed nor taken away. */
  account?: 'login' | 'key' | 'included'
  keyEnd?: string
  /** What the person types in a terminal to sign it in. Absent where only API keys are taken. */
  command?: string
  /** It may also sign in in a window on the computer of the server, which is where the tab is. */
  window?: true
  /** When a limit it reached comes back. */
  resetsAt?: number
}

export type ProviderModels = {
  id: string
  name: string
  models: string[]
  /** What OpenRouter and DeepSeek say of those models, by `@service:model`. */
  offers?: ModelOffer[]
}

/** A model as its tool tells of it. `older`: not one of today's. `efforts`: none means it takes no level. */
export type ModelOffer = { id: string; name: string; older?: boolean; efforts?: string[]; defaultEffort?: string }

/** A service of models. `keyEnd` is there when a key is kept, empty when too short to show. */
export type ProviderInfo = ProviderModels & { address: string; keyEnd?: string }

export type ServiceProblem = 'address' | 'noModels' | 'offline' | 'redirect' | 'key' | 'noResponses' | 'failing'

/** One model of OpenRouter or DeepSeek. Prices are in dollars for a million words. */
export type AiModel = { id: string; name: string; input?: number; output?: number; free?: true }

/** What was asked of OpenRouter or DeepSeek gave. */
export type AiReport = {
  /** The page of the yes. Absent where none comes back to this address: a key is pasted. */
  url?: string
  models?: AiModel[]
  balance?: { amount: number; currency: string }
  problem?: ServiceProblem
}

export type AiQuestion =
  /** Links one with a key, or chooses which of its models stand among those of a bot. */
  | { type: 'linkAi'; id: string; key?: string; models?: string[] }
  | { type: 'enterAi' | 'aiModels' | 'aiBalance'; id: string }

/** What a service of models said when it was tried. */
export type ServiceReport = { models: string[]; problem?: ServiceProblem }

export type Connector = {
  id: string
  name: string
  address: string
  on: boolean
  tools?: number
  /** `signIn` and `signInAgain` wait for the person to sign in. */
  error?: 'offline' | 'refused' | 'signIn' | 'signInAgain'
  /** It signed in, and can leave. */
  signedIn?: true
  /** Of a service that is only looked at, by its key, which is never sent. */
  byKey?: ByKey
  /** Its key in the store, when it came from there. */
  service?: string
  /** Of a program of the computer of the server, the exact command. Told to the owner. */
  command?: string
  /** How its service stands against the list of the store: moved, not answering, or no longer checked. */
  listing?: 'moved' | 'down' | 'unchecked'
  /** The person's own account, not the house's. */
  mine?: true
  /** The picture of its site is at `/connectors/{id}/icon`. */
  icon?: true
  /** The bots that use it, of those the person sees. */
  bots?: BotLevel[]
}

/** A service of the store, as the table of the program or a list of the releases says it. */
export type ListedService = {
  key: string
  name: string
  address: string
  /**
   * By its page in the browser, without entering anywhere, or by a key that is typed. Or: by its
   * parts, one by one (`parts`); by an app of ours (`app`); by a bot people talk to (`chat`); by
   * the password vault its program reads (`vault`); or by an address of this computer (`local`).
   */
  enters: 'browser' | 'open' | 'key' | 'parts' | 'app' | 'chat' | 'vault' | 'local'
  /** What is typed once before anyone uses it. */
  registration?: Registrable
  /** The service this one is a part of, which is the only one listed. */
  part?: string
  /** What the bots read and write through it passes through its company. */
  middle?: boolean
  subject: string
  site: string
  privacy?: string
  money?: boolean
  brazil?: boolean
  /** Only for who makes programs. */
  dev?: boolean
  /** Told only by a list: what it is for, two sentences about it and three things to ask for. */
  words?: { pt: string[]; en: string[] }
}

/** Where whoever asks stands for adding a program of the computer of the server. */
export type ProgramsPlace = 'here' | 'away' | 'docker' | 'server'

/** What a bot may do with a linked service: only read, ask before changing, or do. */
export type ServiceLevel = 'reads' | 'asks' | 'does'

/** Always told. In a change, without a level the service is taken from the bot. */
export type BotLevel = { agentId: string; level?: ServiceLevel }

/** What linking a service came to: done, a page to sign in at, or a service that only takes programs it knows. */
export type LinkedNext = { state: 'ready'; id: string } | { state: 'visit'; id: string; path: string; host: string } | { state: 'unwelcome' } | { state: 'atTheComputer' }

/** How a service is read by its key: in `header`, or as `Authorization: Bearer` without one. */
export type ByKey = { header?: string; reads: KeyedRead[] }

/** One thing that may be read, under the address of the service. */
export type KeyedRead = { name: string; path: string; brings: string }

/** A service offered ready, with everything but its key. */
export type ReadyService = ByKey & { key: string; name: string; address: string; keysAt?: string }

/** What one read gave when it was tried: nothing wrong without `problem`. */
export type TriedRead = {
  name: string
  problem?: 'offline' | 'slow' | 'refused' | 'forbidden' | 'busy' | 'moved' | 'missing' | 'failing' | 'shape'
}

/** What the person does next to sign in to a connector: follows `path` to `host`, or types a client registered to come back to `redirect`. */
export type SignInNext = { path: string; host: string } | { redirect: string } | { atTheComputer: true }

/** A key kept for the agents. Its value is never sent back. */
export type Secret = { id: string; name: string; end: string; agentIds: string[] }

export type Backup = {
  /** Whether one is made every day. */
  daily: boolean
  at?: number
  bytes?: number
  /** The times of the copies of the last 14 days. */
  days: number[]
  failed?: true
  /** Where the copies are, on the computer of the server. */
  folder: string
  copies: { name: string; at: number; bytes: number; before?: true }[]
}

/**
 * `by` is whose browser it is, absent for the owner. `extension` marks the extension in a browser, which only gives tabs.
 * `anywhere` marks one that came in through the account.
 */
export type Session = { id: string; name: string; at: number; current?: true; by?: string; extension?: true; anywhere?: true }

export type NoticeWay = 'push' | 'telegram' | 'whatsapp' | 'slack' | 'discord'

/** A chat that only takes a bot of its own: what Telegram is asked by name. */
export type AppChat = 'slack' | 'discord'

/** What of the store asks to be registered before anyone uses it. */
export type Registrable = 'google' | 'github' | 'slack' | 'slackChat' | 'discord' | 'onepassword' | 'bitwarden' | 'protonpass'

/** `shown` is the id of a client or the name of a bot, empty to who may not change it. `agents`: the bots of a vault. */
export type Registration = { provider: Registrable; house: boolean; shown: string; agents?: string[] }

/** An account of an app that uses Google, by the sign-in (`signedIn`) or by its own password. */
export type GoogleAccount = { id: string; name: string; signedIn: boolean }

export type GoogleApps = { account?: string; mail: GoogleAccount[]; calendar: GoogleAccount[] }

/** How the wait for a chat of Slack or of Discord stands. */
export type ChatWait = {
  /** To tap the one the bot sent, once somebody wrote to it. */
  numbers: number[]
  failed?: 'expired' | 'missed' | 'crowded' | 'often' | 'unsent'
}

/** A link that a phone opens. */
export type PhoneLink = { open: string }
/** Where a phone gets the app, told by `GET /app/android/install`; what there is none of is left out. */
export type PhoneInstall = { android?: PhoneLink; iphone?: PhoneLink }

/** A bot of a chat. `code` is carried by the link of Telegram while it is tied to nobody. */
export type ChatBot = {
  name: string
  tied: boolean
  code?: string
  error?: 'offline' | 'refused'
  /** Of Telegram: a link that opens the chat with the code typed, and the picture of it, over `side` modules. */
  phone?: PhoneLink
  /** Of Slack and of Discord, while the chat is to be tied: where it opens, and the wait. */
  open?: string
  wait?: ChatWait
}

/** What is worth a notice. */
export type NoticeKinds = { requests: boolean; answers: boolean; routines: boolean; limit: boolean; reminders: boolean }

export type Notices = {
  push: NoticeKinds
  telegram: NoticeKinds
  whatsapp: NoticeKinds
  slack: NoticeKinds
  discord: NoticeKinds
  /** Whether a notice carries the beginning of what was said. */
  withText: boolean
  /** Whether what was not read after a while is reminded in Telegram. */
  remindUnread: boolean
  /** What a browser subscribes with. */
  pushKey: string
  /** Whether this browser is told. */
  subscribed: boolean
  /** The bot of Telegram, absent while none is connected. */
  bot?: ChatBot
  /**
   * Linking Telegram by one touch: present for the owner while there is no bot and it is offered.
   * `phone` opens the bot that makes theirs, while the link holds.
   */
  link?: { phone?: { open: string; side: number; path: string }; failed?: 'expired' | 'away' }
  slackBot?: ChatBot
  discordBot?: ChatBot
  /** The number of WhatsApp, when one is linked. */
  number?: {
    number: string
    tied: boolean
    code?: string
    error?: 'offline' | 'refused'
    /** How setting it up at the service stands, which only the owner is told. */
    setup?: NumberSetup
  }
}

/** The server sets the number up by itself: this is how far it got. */
export type NumberSetup =
  | { state: 'configuring' | 'ready' }
  | {
      state: 'failed'
      problem: 'noAddress' | 'key' | 'account' | 'permission' | 'rejected' | 'unreachable' | 'failed'
      /** What the key does not allow. */
      permission?: string
    }

/** The terminals this browser has in the project of the tab, the oldest first. */
export type Terminals = { on: boolean; list: string[]; opened?: string }

/** `ports`: what the apps running in the folder of the project listen on. */
export type PreviewPorts = { on: boolean; ports: number[]; names?: Record<number, string> }

/** What the agent did in the browser. */
export type BrowserDeed = 'open' | 'look' | 'click' | 'type' | 'choose' | 'key' | 'scroll' | 'back' | 'wait' | 'picture' | 'download' | 'handOver' | 'locate'

/** The browser of a conversation, as it is now. Sizes and places are in the pixels of the page. */
export type BrowserState = {
  type: 'state'
  /** Whose it is. Absent before an agent uses one here. */
  agentId: string | null
  url: string
  title: string
  canBack: boolean
  canForward: boolean
  loading: boolean
  /** The person has taken it over. */
  held: boolean
  /** There is a page to see. */
  open: boolean
  width: number
  height: number
  /** Where the agent last acted. */
  mark: { x: number; y: number; width: number; height: number } | null
  /** The box of the proof the person was called to do, while they have the browser. `framed`: it is
   * the frame of the service that asks, whose own box is smaller. */
  proof?: { x: number; y: number; width: number; height: number; framed: boolean }
  log: { deed: BrowserDeed; on: string; ok: boolean | null; afterMs: number }[]
  tabs: BrowserTab[]
  /** Everything is fetched at the site shown, advertising included. */
  whole: boolean
  /** The computer of the account it goes out by, while that does not answer. */
  homeGone?: string
  /** What is being repeated here. */
  replay: BrowserReplay | null
}

export type BrowserTab = { id: string; title: string; url: string; shown: boolean }

/** Something taught being repeated: the step it is at, from 1, and what it waits for. */
export type BrowserReplay = { name: string; step: number; total: number; waiting: { for: 'yes'; on: string } | { for: 'you' } | null }

/** A thing of a page, by what it is, never by where it is. */
export type StepTarget = { role: string; name: string; url: string; near: string }

/** One thing the person did while showing. `yours`: done by them each time, such as a password. */
export type TaughtStep =
  | { do: 'open'; url: string }
  | { do: 'click'; target: StepTarget; signsIn: boolean; passing: boolean }
  | { do: 'type'; target: StepTarget; text: string }
  | { do: 'choose'; target: StepTarget; option: string }
  | { do: 'press' | 'yours'; target: StepTarget | null }
  | { do: 'back' }

export type Taught = { id: string; name: string; steps: TaughtStep[] }

export type BrowserTold =
  | BrowserState
  | { type: 'text'; text: string }
  /** What was noted of what is being shown; null once it ends. */
  | { type: 'teaching'; steps: TaughtStep[] | null }
  /** What the person taught the bot of the page shown. */
  | { type: 'learned'; agentId: string; learned: Taught[] }
  | { type: 'copied'; text: string }
  | { type: 'tooManyTabs' }
  | { type: 'notAddress' }
  | { type: 'refused' }

/** What the person does with the mouse, the keyboard or the clipboard. */
export type BrowserInput =
  | { type: 'mouse'; kind: 'move' | 'down' | 'up' | 'wheel'; x: number; y: number; button?: 'none' | 'left' | 'middle' | 'right'; dx?: number; dy?: number; count?: number; modifiers?: number }
  | { type: 'key'; down: boolean; key: string; code: string; keyCode: number; modifiers: number }
  | { type: 'text'; text: string }

export type BrowserCommand =
  | { type: 'size'; width: number; height: number; scale: number }
  | { type: 'take' | 'give' | 'back' | 'forward' | 'reload' | 'read' | 'copy' | 'newTab' | 'teach' | 'stopRepeat' }
  | { type: 'switchTab' | 'closeTab' | 'repeat' | 'forget'; id: string }
  /** Ends a showing: kept under a name, or thrown away without one. */
  | { type: 'taught'; name?: string }
  /** Fetches everything at the site shown, or no longer. */
  | { type: 'whole'; on: boolean }
  | { type: 'allow'; yes: boolean }
  | { type: 'go'; url: string }
  | { type: 'input'; input: BrowserInput }

export type BrowserEvents = {
  told(told: BrowserTold): void
  /** A JPEG of the page. `shown` asks for the next. */
  picture(jpeg: Blob, shown: () => void): void
  connected(there: boolean): void
}

/** The way to the browser of one conversation, apart from the conversations, as the terminals are. */
export type BrowserLine = { send(command: BrowserCommand): void; close(): void }
export type OpenBrowser = (server: string, conversationId: string, events: BrowserEvents) => BrowserLine

/** What a terminal says. `replay` is what was shown before this connection, which comes first. */
export type TerminalEvents = {
  output(bytes: Uint8Array, replay: boolean, shown: () => void): void
  /** It is gone for good. */
  ended(): void
}

/** The way to one terminal, apart from the conversations so that neither delays the other. */
export type TerminalLine = { type(bytes: Uint8Array): void; close(): void }

/** What goes in the file with everything, told before it is made. */
export type MovePlan = {
  /** Before it is compressed. */
  bytes: number
  files: number
  folders: { from: string; to: string; carried: 'whole' | 'tooBroad' | 'missing' | 'private' }[]
  /** Folders left out because they are made again from the rest. */
  rebuilt: number
  /** Links left out because they lead out of their project. */
  links: number
  unreadable: number
  /** The names of what was sealed with the key that stays. */
  typedAgain: { secrets: string[]; passwords: string[]; card?: string | null; services: string[]; connectors: string[]; routines: string[]; bot?: string | null; number?: string | null; elsewhere?: string | null; items: string[]; calendars: string[]; mail: string[] }
  needsCode: boolean
}

/** Someone at the door of the account. `device` is the browser and system they use, and `at` in milliseconds. */
export type Arrival = { id: string; device: string; near?: string; at: number }

/** The account of the service, through which this computer is reached from anywhere. */
export type AccountPlace = {
  /** The name of this computer, once of an account. */
  name?: string
  /** There is no certificate for the name yet. */
  preparing: boolean
  trouble?: 'offline' | 'clock' | 'certificate' | 'refused'
  /**
   * This page asked to join: it goes to `url`, on the site of the account, which brings it back to
   * `#/joined/<grant>`. `code`, to be compared there, only in a server of before that way.
   */
  joining?: { url: string; code?: string }
  /** The e-mail of the account, with its middle left out. */
  account?: string
  /** Who the person confirmed by e-mail gets in without being asked about. */
  sure?: boolean
  /** There is a certificate of the name that this computer did not ask for. */
  strange?: boolean
  /** The public records of certificates could not be read for days. */
  unchecked?: boolean
  /** Where the accounts are, once the computer ever reached them. */
  site?: string
  /** Lending the internet of this computer, with a service that knows of it. */
  lending?: Lending
  /** The computers of the account that lend theirs. */
  computers?: AccountComputer[]
}

/** A computer of the account to go out by. */
export type AccountComputer = { key: string; name: string }

export type Lending = {
  on: boolean
  /** The other computers that went out by this one, the latest first, with this month's bytes. */
  used: { name: string; bytes: number; lastAt: number }[]
  /** This month, of all, and the most a month. */
  bytes: number
  limit: number
}

/** Where the server is reached from. */
export type Places = {
  /** At its own computer. */
  local: string
  /** Absent while the program has no service of accounts. */
  account?: AccountPlace
  /** Joining an account from here takes the code of the program. */
  needsCode: boolean
}

/** What brings another device in, once. `url` only when it can reach the server. */
export type Pairing = { code: string; seconds: number; url?: string }

/** What asks whether the person is there: its command then takes the confirmation as `code`. */
export type Sensitive =
  | 'setTerminal'
  | 'leaveAccount'
  | 'setAutostart'
  | 'setAwake'
  | 'export'
  | 'setAccountSure'
  | 'removeServer'

/** What the phone announced, of the apps its person picked, and what they see of it. */
export type PhoneNoticeQuestion = { type: 'takePhoneNotices'; notices: PhoneNotice[] } | { type: 'phoneNotices' }

export type PlacesQuestion =
  | { type: 'places' }
  /**
   * Where the computer is open to others besides, `joinAccount` takes the code of the program.
   * Away from it, `leaveAccount` and `setAccountSure` take that code or a confirmation of the site.
   */
  | { type: 'joinAccount' | 'leaveAccount'; code?: string }
  /** What the site gave the page that asked to join. */
  | { type: 'joinedAccount'; grant: string }
  | { type: 'cancelJoin' }
  /** The page goes to the address answered, and the site brings back `#/confirmed/<confirmation>`. */
  | { type: 'confirmPerson'; action: Sensitive }
  | { type: 'setAccountSure'; on: boolean; code?: string }
  /** Whether the other computers of the account go out by the internet of this one. */
  | { type: 'setLending'; on: boolean }
  /** Whether who waits at the door is the person. */
  | { type: 'answerArrival'; id: string; yes: boolean }
  | { type: 'pair' }
  /** A code for the extension, typed in it with the address it is answered with. */
  | { type: 'linkExtension' }

/** What the computer of the server has. */
export type Computer = {
  system: 'linux' | 'macos' | 'windows'
  /** In bytes, as `free`. */
  memory?: number
  free?: number
  internet: boolean
  /** The one the bots use. */
  browser?: string
  /** A container, where what is of the computer is not the program's to change. */
  contained: boolean
}

/** What keeps the program running. */
export type Upkeep = {
  /** Whether it starts with the computer. Absent where it cannot be made to. */
  autostart?: boolean
  /**
   * Whether the computer is kept from sleeping: not asked, kept awake now, let go while on
   * battery, or not taken by the system. Absent where that is not for the program.
   */
  awake?: 'off' | 'held' | 'battery' | 'refused'
  /** What one button does about a refusal: at the computer of the server, or away from it. */
  awakeFix?: 'allow' | 'settings' | 'away'
  /** Where new bots work. */
  folder: string
  /** The window and the icon by the clock. Absent where there are none to choose. */
  opening?: Opening
  /** Turning it off takes the code of the program. */
  needsCode: boolean
}

/** How the program opens on its computer. */
export type Opening = {
  /** In a window of its own, otherwise in the usual browser. */
  window: boolean
  /** With an icon by the clock. */
  icon: boolean
  /** The desktop shows no icons by the clock. */
  unshown?: boolean
  /** No browser there opens a window of its own. */
  unopened?: boolean
}

/** The preparing of a new server, of its owner, and the first bot of anyone, left for later. */
export type PreparingQuestion =
  | { type: 'computer' }
  | { type: 'upkeep' }
  /** Turning it on takes the code of the program, always. */
  | { type: 'setAutostart'; on: boolean; code?: string }
  /** The same rule of the code. */
  | { type: 'setAwake'; on: boolean; code?: string; fix?: true }
  | { type: 'setBotsFolder'; path: string }
  | { type: 'setOpening'; window: boolean; icon: boolean }
  /** Stops the server. Taken from its own computer only. */
  | { type: 'shutDown' }
  | { type: 'prepare'; step: number }
  | { type: 'botLater' }
  /** Downloads the browser of the bots now, and brings first what the system lacks. */
  | { type: 'getBrowser' }

/** The disk of the server, in bytes. `voice`: with the browsers, without what can be cleaned. */
/** `bots`: what the conversations, files and browser of each take, the most first. */
export type Space = { total: number; used: number; files: number; backups: number; voice: number; cleanable: number; extras: Extra[]; bots: { agentId: string; bytes: number }[] }

/** A program installed for a task, from the list of the server. */
export type Extra = { key: string; bytes: number }

/** `went`: how the last time asked for went, and `failed` when everything stayed as it was. */
export type Moments = { points: { at: number; name: string }[]; earliest?: number; went?: { at: number; failed: boolean } }

/**
 * What going back to `at` leaves out, the first of it of when, and how many are using the server.
 */
export type Ahead = { at: number; messages: number; files: number; first: number | null; people: number }

/** Why a file brought does not open. */
export type CopyShut = 'needsPassword' | 'wrongPassword' | 'damaged' | 'notACopy' | 'newer'

export type ToolsInDay = { on: boolean; tools: { engine: CliEngine; version: string; changedAt?: number; failed?: string }[] }

export type CheckKind = 'backup' | 'disk' | 'database' | 'tidy' | 'claude' | 'codex' | 'signIn' | 'apps' | 'calendars' | 'mail'

/**
 * How the server is. `room`: what is left of the disk and all of it; `memory`: what is in use and all
 * of it. `fall`: the last stop nobody asked for. `away`: the address that waits for signs of life.
 */
export type ServerHealth = {
  since: number
  fall?: { from: number; to: number }
  room?: [number, number]
  memory?: [number, number]
  working: number
  copyAt?: number
  away?: string
  unanswered: boolean
  figures: boolean
}

export type BinKind = 'conversation' | 'bot' | 'routine' | 'automation' | 'flow' | 'note' | 'page' | 'livePage' | 'folder' | 'file' | 'thing'

/**
 * One thing in the bin. `subject` is the id of what was removed. `sort` is the extension of a file
 * or the kind of a thing. `by` is who removed it, when it was not who reads.
 */
export type BinEntry = { id: string; kind: BinKind; subject: string; name: string; sort?: string; at: number; by?: string }

/** What an entry pointed to that was gone when it came back. */
export type BinMissing = 'bot' | 'flow' | 'conversation' | 'folder' | 'link'

export type BroughtBack = { kind: BinKind; subject: string; missing: BinMissing[]; conversationId?: string }

/** What each person removed or was theirs, which stays thirty days. */
export type BinQuestion =
  | { type: 'bin' }
  /** Named by the entry, or by what was removed. */
  | { type: 'binBack'; id: string }
  | { type: 'binErase'; id: string }
  | { type: 'binEmpty' }

/** How many things are in order, and each that is not. `days`: since the last copy. */
export type Checkup = { ok: number; problems: { kind: CheckKind; name?: string; days?: number }[]; server?: ServerHealth }

/** Another program that may ask some bots. Without `until`, it has no end. */
export type AppKey = { id: string; name: string; bots: string[]; until?: number }

/** `conversationId` is where the bot answered. `tookMs` is absent while it is at work. */
export type AppAsk = { number: number; at: number; text: string; conversationId?: string; bot?: string; refused: boolean; tookMs?: number }

export type ConnectorUse = { id: string; name: string; calls: number; limit?: number }

/** Another server of the person, or a bucket of a service that speaks S3. */
export type CopyKind = 'server' | 'bucket'

/** How the copy kept elsewhere stands. `takes`: the copies of another server are kept here. */
export type Copies = {
  sends: boolean
  kind: CopyKind
  address: string
  region?: string
  accessKey?: string
  sentAt?: number
  sentBytes?: number
  failed: boolean
  takes: boolean
  /** What the person calls the server of the account the copies go to. */
  server?: string
  /** And the one whose copies are kept here. */
  keeps?: string
}

/** Why the server was out: by its own marks and what the system says, never a guess. */
export type WhyOut = 'off' | 'restarted' | 'memory' | 'power' | 'stopped'

/** What "Consertar" looks at, in the order it does. */
export type FixPart = 'disk' | 'database' | 'internet' | 'clock' | 'certificate' | 'claude' | 'codex' | 'browser' | 'voice' | 'copy'

/** What is missing that only a person gives. */
export type FixWhy = 'full' | 'damaged' | 'offline' | 'unreached' | 'wrongTime' | 'noCertificate' | 'notThere' | 'signedOut' | 'notCopied' | 'unknown'

/** `fixed` was not right and was put right. */
export type FixFound = { part: FixPart } & ({ state: 'fine' | 'fixed' } | { state: 'needs'; why: FixWhy })

/** The looking that goes on, or how the last one ended. */
export type Fixing = { running: boolean; now?: FixPart; found: FixFound[]; tookMs?: number }

/** One thing that happened to the server. */
export type Mark = { at: number } & (
  | { what: 'out'; from: number; why: WhyOut }
  | { what: 'version'; from: number; version: string; newer: boolean }
  | { what: 'wentBack'; to: number }
  | { what: 'notWentBack' }
  | { what: 'copied'; bytes: number }
  | { what: 'notCopied' }
  | { what: 'repaired'; part: FixPart }
  | { what: 'diskShort' }
  | { what: 'freed'; bytes: number }
  | { what: 'toolUpdated'; tool: string; version: string }
  | { what: 'serverConfirmed'; server: string }
  | { what: 'copyHandedOver'; server: string }
)

/**
 * How a removal of the server goes. `at`: when the erasing starts, absent while the copy is made.
 * `download`: the copy is waited for from the person. `programGoes`: the program is taken away too.
 */
export type Removal = { at?: number; download?: true; erasing?: true; programGoes?: true }

/** What each question about keeping the server well is answered with, all under `care`. */
type CareAnswers = {
  space: Space
  cleanSpace: Space
  answerCard: { extras: Extra[] }
  removeExtra: { extras: Extra[] }
  careAlone: { on: boolean; space: boolean }
  setCareAlone: { on: boolean; space: boolean }
  /** The newest first, of the last 90 days. */
  happened: { marks: Mark[] }
  /** Starts to look at everything, unless that is going on. */
  fix: Fixing
  fixing: Fixing
  removeServer: { removal?: Removal }
  giveUpRemoval: { removal?: Removal }
  moments: Moments
  goBack: Moments
  ahead: Ahead
  downloadCopy: { address: string }
  openCopy: Ahead | { why: CopyShut }
  goBackOpened: Moments
  toolsInDay: ToolsInDay
  setToolsInDay: ToolsInDay
  checkup: Checkup
  repair: Checkup
  setAwayAddress: Checkup
  /** The key comes only when they were just turned on. */
  setFigures: { key?: string; address: string }
  appKeys: { keys: AppKey[] }
  /** The one time the key is shown. */
  makeAppKey: { key: string; address: string }
  removeAppKey: { keys: AppKey[] }
  appAsks: { asks: AppAsk[] }
  connectorUses: { uses: ConnectorUse[] }
  limitConnector: { uses: ConnectorUse[] }
  copies: Copies
  /** A new key to lock the copies with, of which nothing is kept yet. */
  copyKey: { key: string; address: string }
  copyToServer: Copies
  showCopiesKey: { key: string; address: string }
  setCopies: Copies
  stopCopies: Copies
  stopTakingCopies: Copies
  lookForCopies: CopiesThere
  restoreCopy: { restore?: Restore }
  restoreState: { restore?: Restore }
  stopRestore: { restore?: Restore }
  answerCopyAsk: Copies
}

/** A storage service the program reaches by its name, with the two keys of the person. */
export type StorageService = 'amazon' | 'backblaze' | 'wasabi'

/** What the other servers of the account keep, and the names of those that did not answer. */
export type CopiesThere = {
  copies: { server: string; keeper: string; label: string; at: number }[]
  silent: string[]
  /** They take no asking while getting in by e-mail is off there. `url`: where its owner turns it on. */
  closed: { server: string; keeper: string; url: string }[]
}

/** How bringing a copy to this empty server stands. `url`: where the owner of the keeper says yes. */
export type Restore = {
  server: string
  keeper: string
  url: string
  step: 'waits' | 'bringing' | 'restarting' | 'failed'
  failed?: 'refused' | 'expired' | 'offline' | 'space' | 'damaged' | 'newer' | 'notEmpty'
  done: number
  total: number
}

/** Only the owner asks these. */
export type CareQuestion =
  | { type: 'space' }
  | { type: 'cleanSpace' }
  | { type: 'happened' }
  | { type: 'fix' }
  | { type: 'fixing' }
  /**
   * Answered once the copy is out. `code`: as `setAwake` takes it, or a confirmation of the site.
   * Nothing is erased for five minutes, in which `giveUpRemoval` stops it.
   */
  | { type: 'removeServer'; name: string; copy: boolean; code?: string }
  | { type: 'giveUpRemoval' }
  | { type: 'moments' }
  /** Starts the server again, as it was then. */
  | { type: 'goBack'; at: number }
  | { type: 'ahead'; at: number }
  /** The address that downloads a copy of now, locked when a password is given. */
  | { type: 'downloadCopy'; password?: string }
  /** Opens the file sent to `/own-copy`. */
  | { type: 'openCopy'; password?: string }
  /** Starts the server again, as the file opened has it. */
  | { type: 'goBackOpened' }
  | { type: 'toolsInDay' }
  /** The one touch on a card the bot prepared, or its "not now". */
  | { type: 'answerCard'; id: string; yes: boolean }
  | { type: 'removeExtra'; key: string }
  | { type: 'careAlone' }
  | { type: 'setCareAlone'; on: boolean; space: boolean }
  | { type: 'setToolsInDay'; on: boolean }
  | { type: 'checkup' }
  | { type: 'repair'; check: CheckKind }
  | { type: 'setAwayAddress'; address?: string }
  | { type: 'setFigures'; on: boolean }
  | { type: 'appKeys' }
  | { type: 'makeAppKey'; name: string; bots: string[]; until?: number }
  | { type: 'removeAppKey'; id: string }
  | { type: 'appAsks'; id: string }
  | { type: 'connectorUses' }
  | { type: 'limitConnector'; id: string; limit?: number }
  | { type: 'copies' }
  | { type: 'copyKey' }
  | { type: 'setCopies'; address?: string; region?: string; service?: StorageService; accessKey?: string; secret?: string; lockedWith?: string }
  | { type: 'copyToServer'; server: string; confirmed?: boolean }
  | { type: 'showCopiesKey'; kept: boolean }
  | { type: 'stopCopies' }
  | { type: 'stopTakingCopies' }
  | { type: 'lookForCopies' }
  | { type: 'restoreCopy'; server: string }
  | { type: 'restoreState' }
  | { type: 'stopRestore' }
  | { type: 'answerCopyAsk'; id: string; yes: boolean }

/** How the way to the server went since this tab opened: the delays of its answers, and each time it fell. */
export type LinkQuality = { delays: number[]; drops: number[] }

export type Settings = {
  engines: EngineInfo[]
  accounts: AccountInfo[]
  providers: ProviderInfo[]
  choices: { autoSwitch: boolean; autoWait: boolean }
  limitUsd?: number
  dayLimitUsd?: number
  /** The part of every usage limit kept for the conversations of the person. */
  keptPercent?: number
  spare?: Spare
  /** The percent of a limit left from which the spare one answers. 0: only at the end. */
  spareAt?: number
  connectors: Connector[]
  secrets: Secret[]
  backup: Backup
  sessions: Session[]
  notices: Notices
  registrations: Registration[]
  /** The page where the person is entering a password vault right now. */
  vaultPage?: string
  google: GoogleApps
  /** What a person enters with nothing registered in this server, and whether that is out. */
  entry: { providers: ('google' | 'microsoft' | 'github' | 'slack')[]; down: boolean }
  /** `needsCode`: turning it on takes the code of the program. */
  terminal: { on: boolean; needsCode: boolean }
  /** Whether the cards of links are made. */
  linkCards: boolean
  /** What a list of the releases changed in the services of the store. */
  store?: { services?: ListedService[]; down?: string[]; gone?: string[] }
  /** Told to the owner. */
  programs?: ProgramsPlace
}

/** What changes inside one conversation. */
export type ConversationEvent =
  | { type: 'conversation'; conversation: Conversation }
  | { type: 'team'; conversationId: string; agentIds: string[] }
  | { type: 'title'; conversationId: string; title: string }
  /** Deleted, with everything in it. */
  | { type: 'removed'; conversationId: string }
  /** A message taken away: the run that wrote it found nothing to tell. */
  | { type: 'gone'; conversationId: string; messageId: string }
  /** A message was offered to be taken apart, to whoever wrote it (`by`), or no longer waits for that. */
  | { type: 'offer'; conversationId: string; messageId: string; state: 'open' | 'kept' | 'separated'; by?: string }
  | { type: 'serviceOffers'; conversationId: string; personId: string; offers: ServiceOffer[] }
  | { type: 'message'; conversationId: string; message: Message }
  | { type: 'text'; conversationId: string; messageId: string; text: string }
  | { type: 'step'; conversationId: string; messageId: string; step: Step }
  | { type: 'approval'; conversationId: string; messageId: string; approval: Approval }
  | { type: 'closed'; conversationId: string; messageId: string; next?: string; spent?: AnswerTimes; tookMs?: number }
  /** Every pinned message: it replaces the ones before. */
  | { type: 'pins'; conversationId: string; messageIds: string[] }
  | { type: 'reacted'; conversationId: string; messageId: string; reactions: Reaction[] }
  /** Every line: it replaces the ones before. */
  | { type: 'trips'; conversationId: string; trips: Trip[] }
  | { type: 'modelChanges'; conversationId: string; modelChanges: ModelChange[] }
  /** How a message of the person stands now: both replace what was there. */
  | { type: 'marked'; conversationId: string; messageId: string; answered?: Chosen; readBy?: string }
  /** A row under a message: what a bot changed, a place to open or things to ask for, or a change undone. */
  | { type: 'adjusted'; conversationId: string; messageId: string; adjustment: Adjustment }
  | { type: 'sourced'; conversationId: string; messageId: string }
  /** The whole list: it replaces the one before. */
  | { type: 'activities'; conversationId: string; activities: Activity[]; waiting?: string[] }
  /** A message that waited says something else. */
  | { type: 'reworded'; conversationId: string; messageId: string; text: string }
  | { type: 'carded'; conversationId: string; messageId: string; card: Card }
  /** A vote was answered, or the notes of the subject added to: whoever shows it asks again. */
  | { type: 'voted'; conversationId: string; voteId: string }
  | { type: 'noted'; conversationId: string }
  | { type: 'changes'; conversationId: string; changes?: Changes }
  | { type: 'attachments'; conversationId: string; attachments: Attachment[] }
  | { type: 'calls'; conversationId: string; calls: Call[] }
  | { type: 'meetings'; conversationId: string; meetings: Meeting[] }

type WorkspaceEvent = { type: 'workspace'; workspace: Workspace }

export type AlarmProblem = 'permission' | 'notices' | 'past' | 'missing' | 'full' | 'invalid'

export type Alarm = { id: string; when: string; label?: string }

/** The app of a phone is asked about its alarms. No page is ever asked. */
export type AlarmAsked = { type: 'alarm'; id: string } & (
  | { do: 'set'; at?: string; minutes?: number; label: string }
  | { do: 'list' }
  | { do: 'remove'; alarm: string }
)

/** This browser is to look otherwise: a bot changed it when asked from here. */
export type Appearance = { type: 'appearance'; setting: keyof Look; value: string }

/** How the app looks in one browser. */
export type Look = {
  theme: 'light' | 'dark' | 'system'
  language: Language
  letters: 'normal' | 'large' | 'larger'
  /** The apps of the menu as this browser shows it. */
  menu?: string[]
}

/** One row under a message. With `before` and `after` it is a change; without, a place to open or, as `examples`, things to ask for. */
export type Adjustment = { id: string; setting: string; name?: string; before?: string; after?: string; undone: boolean }

/** A change that waits for a yes. */
export type Proposed = {
  setting: string
  name?: string
  before: string
  after: string
  /** The other lines of a card that changes more than one thing. */
  also?: Proposed[]
}

/** What can be put in order. */
export type Arrangeable = 'bot' | 'group' | 'app' | 'made' | 'unread'

export type MutedKind = 'bot' | 'group'

/** For how long notices are turned off. */
export type MuteSpan = 'hour' | 'today' | 'always'

/** The order of one person, each list in it. */
export type Arrangement = {
  /** Every bot but the main one, the pinned first. Empty until the person moves one. */
  bots: { id: string; pinned?: boolean }[]
  /** The pinned groups only: the others go by when they were last used. */
  groups: string[]
  /** The apps of the menu. Empty until the person chooses. */
  apps: string[]
  /** The bots this person does not list. They go on working. */
  hidden?: string[]
  /** What was pinned of what the bots made. */
  made?: string[]
  /** The conversations the person marked as not read. */
  unread?: string[]
  /** The bots and groups whose notices they turned off, until `until` when it has an end. */
  muted?: { id: string; until?: number }[]
  /** The bots they keep in a folder. */
  shelved?: { id: string; folder: string }[]
  /** The models they keep out of the lists where one is chosen, as `engine:model`. */
  models?: string[]
  /** The program the way they have it. */
  way?: OwnWay
}

/** The home screen as a person arranged it. A card in neither list keeps its own place. */
export type HomeWay = { order: string[]; hidden: string[] }

export type OwnWay = {
  /** The key of the app that opens on entering; home without one. */
  opens?: string
  /** Only the keys they changed. */
  keys?: Partial<Record<string, string>>
  /** The short sounds. */
  sounds?: boolean
  /** The one heard when a bot finishes; the bell without one. */
  sound?: Chime
  home?: HomeWay
}

/** Only what is named changes. A key given as `null` goes back to how it comes. */
export type OwnWayChange = { opens?: string; keys?: Record<string, string | null>; sounds?: boolean; sound?: Chime; home?: HomeWay }

export type Chime = 'bell' | 'drop' | 'ring'

export type Arranged = { type: 'arranged'; order: Arrangement }
/** Another tab of this person looked at a conversation. */
export type Looked = { type: 'looked'; conversationId: string }
/** Why an answer was brought to the person. `subject` names what turning it off is about. */
export type WhyNotice = { line: string; subject: string; off: boolean }
/** How a notice asked for to try them went by one place. Without `why` it arrived. */
export type Trial = { way: NoticeWay; here?: boolean; why?: 'off' | 'gone' | 'refused' | 'offline' | 'untied' | 'closed' | 'blocked' }
/** What a person asks of the notices themselves. */
export type NoticeQuestion =
  | { type: 'testNotices'; language: Language }
  | { type: 'whyNotice'; conversationId: string; messageId: string; language: Language }
  | { type: 'quietNotice'; conversationId: string; messageId: string; quiet: boolean }

/** Where the background of the menu shows: at its top, in the whole of it, or behind the first page too. */
export type BackgroundWay = 'top' | 'menu' | 'home'

/** The scenes of the background, in the order in which they change by the day. */
export const SCENES = ['garden', 'sea', 'mountains', 'city', 'space', 'balls', 'balloons', 'photo'] as const

export type Scene = (typeof SCENES)[number]

export type BackgroundChoice = {
  way: BackgroundWay
  scene: Scene
  /** Day and night by the clock of the device, instead of by the theme. */
  hour: boolean
  /** The next scene each day. */
  daily: boolean
  /** No background: the menu is plain. */
  plain: boolean
}

/** What one person chose, and the photo they gave, if they gave one: its colour and when it was kept. */
export type Background = BackgroundChoice & { photo?: { color: string; taken: number } }

/** Sent as a tab opens, and again when the person changes it. */
export type BackgroundTold = { type: 'background'; background: Background }
/** How the calls of whoever the tab is stand: sent as it opens, and again when they change. */
export type Phoned = { type: 'phone'; phone: Phone }

/** Where one thing is taken: ahead of `before`, or last. */
export type Move = { pinned: boolean; before?: string }

/** What is of one person in a conversation, sent to their tabs alone. Each replaces what was there. */
export type OwnNews =
  | { type: 'favourites'; conversationId: string; messageIds: string[] }
  | { type: 'scheduled'; conversationId: string; scheduled: Scheduled[] }
  | { type: 'apart'; conversationId: string; answers: ApartAnswer[] }
  | { type: 'missed'; conversationId: string; missed: Missed }

export type ServerEvent =
  /** How the person stands with being away, or answering for who is, changed. */
  | { type: 'away' }
  | OwnNews
  | Arranged
  | Looked
  | BackgroundTold
  | Phoned
  | { type: 'link'; link: Link }
  | { type: 'upload'; conversationId: string; upload: Upload }
  | Refused
  | WorkspaceEvent
  | Appearance
  | ConversationEvent

/** A frame from the server. `seq` grows by one numbering for the whole run of the server. */
export type ServerFrame =
  /** A part of the list of conversations that the workspace did not bring. */
  | { type: 'listed'; conversations: ConversationSummary[]; rest: number }
  /** `name` is what the server is called, when there is a name to say. */
  | { type: 'welcome'; run: string; me?: Me; version?: string; contract?: number; least?: number; name?: string }
  | ({ type: 'reply'; request: number; error?: string; reason?: Reason; code?: string } & Partial<ReplyData>)
  | WorkspaceEvent
  | CallNews
  | OwnNews
  | Arranged
  | Looked
  | BackgroundTold
  | Phoned
  | Appearance
  | AlarmAsked
  | (ConversationEvent & { seq: number })

/** `driving`: said from a car, so the answer is made to be heard there. */
export type NewMessage = Pick<Message, 'id' | 'text' | 'quotes' | 'uses'> & { driving?: true }

/** A command whose answer, or whose refusal, the screen waits for, because the person can do something about it. */
/** What is done to the bots, and the line of the board: the screen waits to say it could not. */
export type MeetingQuestion =
  /** Marks a meeting of a group, when none is marked. `zone` is the one of the browser. */
  | { type: 'meetingPlan'; conversationId: string; zone: string }
  | { type: 'meetingSave'; id: string; edit: MeetingEdit }
  /** Begins it in writing: by voice, the call begins it. `meetingPass` gives the word to the next. */
  | { type: 'meetingStart' | 'meetingPass' | 'meetingEnd'; id: string }
  /** The switch of a task of the record. */
  | { type: 'meetingKeep'; id: string; point: string; kept: boolean }
  /** Puts on the board the tasks that are switched on. */
  | { type: 'meetingConfirm'; id: string }

export type TeamCareQuestion =
  /** Without an hour, they go on. */
  | { type: 'pause'; agentIds: string[]; until?: number }
  | { type: 'pauseRun'; runId: string; paused: boolean }
  | { type: 'hide'; agentIds: string[]; hidden: boolean }
  | { type: 'retire'; agentId: string; heir?: string }
  | { type: 'unretire'; agentId: string }
  /** Has these cards of the board begin one after the other. None empties the line. */
  | { type: 'lineUp'; projectId: string; ids: string[] }
  | { type: 'retiring'; agentId: string }
  /** Answered with the bots left as they were, changed by somebody else meanwhile. */
  | { type: 'changeBots'; projectId: string; changes: BotChange[] }
  | { type: 'boardLine' }

/** The first days, the month and the models a person keeps out of their lists. */
export type HelpQuestion =
  | { type: 'closeFirstSteps' }
  /** From `from` up to `to`, the month of the one who asks by their own clock. */
  | { type: 'month'; from: number; to: number }
  | { type: 'hideModel'; model: string; hidden: boolean }

/** Notes of a meeting of people. The sound goes apart, by `Connection.notePiece`. */
export type NotingQuestion =
  /** Only a touch of the person leads to this. */
  | { type: 'notingStart'; conversationId: string; title: string }
  /** `today` is the day where the person is, `YYYY-MM-DD`. Answers whether anything was heard. */
  | { type: 'notingFinish'; id: string; today: string }

/** Mending, taking away and explaining again what was said, and old conversations that leave. */
export type SaidQuestion =
  /** The person's last message, mended and sent again. What came before is kept, unread by bots. */
  | { type: 'mend'; conversationId: string; messageId: string; message: NewMessage }
  /** `version` counts from 1. */
  | { type: 'showVersion'; conversationId: string; messageId: string; version: number }
  /** With `attachmentId`, only that file, with what was answered. There is no going back. */
  | { type: 'erase'; conversationId: string; messageId: string; attachmentId?: string }
  | { type: 'explain'; approvalId: string }
  | { type: 'leaving' }
  /** `months` absent keeps every conversation. */
  | { type: 'leaveOld'; months?: number }
  | { type: 'keepOld'; conversationId: string }
  /**
   * Goes to who takes care of this server and, when `reportsOnward` says there is where, the reason
   * and the note also to who makes anarchy; the answer of the bot goes there only with `answer`.
   */
  | { type: 'reportAnswer'; conversationId: string; messageId: string; reason: ReportReason; note: string; answer?: boolean }
  | { type: 'reportsOnward' }
  | { type: 'answerReports' }
  | { type: 'closeAnswerReport'; id: number }

/** What is a person's own of the server, and the account they erase. */
export type OwnQuestion =
  /**
   * A guest goes at once and the connection ends with no answer. Anyone else of the house has some
   * days to come back, only reading meanwhile. The owner cannot.
   */
  | { type: 'eraseAccount' }
  | { type: 'stay' }
  | { type: 'ownData' }
  /** `days` absent keeps every recording. */
  | { type: 'setAudioDays'; days?: number }
  /** Answers with an address that downloads, once, what is the person's. */
  | { type: 'takeOwnData' }
  | { type: 'entries' }
  /** "It was not me": ends what the line let in. */
  | { type: 'disownEntry'; id: number }

/** What a person is told of their own account. */
export type OwnState = { leavesAt?: number; audioDays?: number }

export type EntryKind = 'entered' | 'invited' | 'wrongCode' | 'refused' | 'codeChanged' | 'role' | 'leaving' | 'staying' | 'sentAway'

/** One line of who entered and what was refused. `open` when the browser it let in is still in. */
export type Entry = {
  id: number
  at: number
  personId: string
  by?: string
  kind: EntryKind
  /** The browser and system, empty when there is none to say. */
  device: string
  place: 'here' | 'home' | 'away' | ''
  times: number
  open: boolean
}

export type ReportReason = 'offensive' | 'dangerous' | 'wrong' | 'other'

/** `by` is empty when whoever reported it has no name, as the owner may not. */
export type AnswerReport = { id: number; at: number; by: string; bot: string; text: string; reason: ReportReason; note: string }

/** What the person chose about old conversations, and which are about to leave. */
export type Leaving = { months?: number; conversations: { conversationId: string; title: string; on: number }[] }

/** What a person does with a conversation that the screen waits to hear it could not. */
export type ConversationQuestion =
  | { type: 'favourite'; conversationId: string; messageId: string; on: boolean }
  | { type: 'queue'; conversationId: string; change: QueueChange }
  | { type: 'schedule'; conversationId: string; message: NewMessage; at: number }
  | { type: 'reschedule'; conversationId: string; messageId: string; text: string; at: number }
  | { type: 'unschedule'; conversationId: string; messageId: string }
  /** An answer sent on to groups, each with the id of its copy there. */
  | { type: 'sendOn'; conversationId: string; messageId: string; targets: { conversationId: string; messageId: string }[] }

/** A question asked before a bot is made, with answers to pick from. */
export type PrepareQuestion = { question: string; options: string[] }

export type BotTrial = { ask: string; expect: string; answer?: string; former?: string }

/** `cost` is of the last round, in dollars, when the tool said. */
export type BotTrials = { trials: BotTrial[]; cost?: number }

/** What a bot has to read before it begins. A file goes as the text the browser read of it. */
export type Studied = { pages: string[]; files: { name: string; text: string }[] }

export type Learnt = { sentences: string[]; unread: string[] }

export type SkillUsers = { everyone: boolean; used: { agentId: string; uses: number; usedAt: number }[] }

export type BotOffered = { id: string; label: string; times: number }

/** A change of a shared memory that waits for who wrote it. Without `after` it would be removed. */
export type NoteChange = { id: string; before: string; after?: string; by: string }

/** `waiting`: another asked to change it, and who wrote it has not said. */
export type GroupFact = { id: string; text: string; waiting?: boolean }

/** About bots that prepare themselves, and memory. */
export type PreparedQuestion =
  | { type: 'askToPrepare'; engine: Engine; model: string; name: string; job: string }
  | { type: 'botTrials'; agentId: string }
  | { type: 'putBotTrials'; agentId: string; trials: { ask: string; expect: string }[] }
  | { type: 'runBotTrials'; agentId: string; projectId: string }
  | { type: 'studyBot'; agentId: string; projectId: string; given: Studied }
  | { type: 'skillUsers'; id: string }
  | { type: 'shareSkill'; id: string; agentIds: string[]; everyone: boolean }
  | { type: 'botOffer'; conversationId: string }
  | { type: 'answerBotOffer'; id: string }
  | { type: 'botCarer'; agentId: string }
  | { type: 'setBotCarer'; agentId: string; person?: string }
  | { type: 'noteChanges' }
  | { type: 'answerNoteChange'; id: string; accept: boolean }
  | { type: 'groupFacts'; conversationId: string }
  | { type: 'putGroupFact'; conversationId: string; id?: string; text: string }
  | { type: 'removeGroupFact'; conversationId: string; id: string }

export type Question =
  | BinQuestion
  | PreparedQuestion
  | SaidQuestion
  | OwnQuestion
  | ConversationQuestion
  | NotingQuestion
  /** A piece of an answer goes to a side subject, a new conversation. */
  | { type: 'takeAside'; conversationId: string; messageId: string; newConversationId: string }
  /** What a side subject found goes back to the conversation it left. */
  | { type: 'bringBack'; conversationId: string; messageId: string }
  | { type: 'linkCard'; conversationId: string; messageId: string; url: string }
  | TeamCareQuestion
  | HelpQuestion
  | InsideQuestion
  | MeetingQuestion
  /** Where an answer came from. */
  | { type: 'sources'; conversationId: string; messageId: string }
  /** `until` is an older message that has to come, with everything in between. */
  | { type: 'older'; conversationId: string; before: string; until?: string }
  | { type: 'search'; text: string; projectId?: string; filters?: SearchFilters }
  /** `offset` is how far the clock here is ahead of UTC, in minutes. */
  | { type: 'usage'; month: string; offset: number }
  /** The year of who asks, and of nobody else. */
  | { type: 'myYear'; offset: number }
  /** Asks the tools what they have not been asked lately, which spends nothing. */
  | { type: 'accountLimits' }
  | { type: 'voice' | 'voiceCancel' | 'voiceRemove' | 'voiceOwn' }
  | { type: 'setVoiceOwn'; own: VoiceOwn }
  /** `english`: the voice of English too. */
  | { type: 'voiceInstall'; english: boolean }
  | { type: 'callStart'; conversationId: string; language: Language; phone: boolean }
  /** Takes the call that rings. */
  | { type: 'callAnswer'; ringId: string; language: Language; phone: boolean }
  | { type: 'callDecline'; ringId: string }
  /** Takes to this tab the call the person has on another device. */
  | { type: 'callTake'; callId: string; language: Language; phone: boolean }
  | { type: 'callBack' | 'callHangUp'; callId: string }
  /** The latest sentence that began to sound, and whether all the sound has played. */
  | { type: 'callPlayed'; callId: string; sentence: number; done: boolean }
  /** The card of a request is on the screen. */
  | { type: 'callCardShown'; callId: string; approvalId: string }
  | { type: 'callRecord'; callId: string; on: boolean }
  | { type: 'callInvite'; callId: string; agentId: string }
  | { type: 'callDismiss'; callId: string; agentId: string }
  /** The person holds to speak, or let go and what they said is sent. */
  | { type: 'callHold'; callId: string; held: boolean }
  /** A yes or a no said to a request, by the rule of the yes of a call. */
  | { type: 'answerSaid'; approvalId: string; said: string; language: Language }
  /** What the bots made that may be heard. Each piece is spoken at `/listen/{id}`. */
  | { type: 'listening'; language: Language }
  | { type: 'folders'; path: string }
  /** `client` is typed when the server registers nobody by itself. */
  | { type: 'signIn'; id: string; client?: { id: string; secret?: string } }
  | { type: 'linkService'; service: string; house?: boolean }
  | { type: 'addProject'; path: string }
  /** Changes the project of this tab. */
  | { type: 'project'; projectId: string }
  | { type: 'profile'; agentId: string }
  | { type: 'createAgent'; agentId: string; profile: Profile }
  | { type: 'updateAgent'; agentId: string; profile: Profile }
  | { type: 'removeAgent'; agentId: string }
  /** Everything the program has, or the simple screens, for whoever asks. */
  | { type: 'setMode'; advanced: boolean }
  /** `pinned` keeps a bot or a group on top, and for an app says whether it is in the menu. */
  | ({ type: 'arrange'; kind: Arrangeable; id: string } & Move)
  /** Turns the notices of a bot or a group off, or without `lasting` back on. With `routines`, only what their routines tell. */
  | { type: 'mute'; kind: MutedKind; id: string; lasting?: MuteSpan; routines?: boolean }
  /** Keeps a bot in a folder, or without one out of every folder. */
  | { type: 'shelve'; agentId: string; folderId?: string }
  /** The menu this browser already had, taken when the person has none on the server. */
  | { type: 'startMenu'; keys: string[] }
  | ({ type: 'setBackground' } & BackgroundChoice)
  | { type: 'removeBackgroundPhoto' }
  /** What whoever asks writes about themselves. `photo` is a new one, in base64. */
  | { type: 'setMe'; name: string; callsMe: string; color?: InitialColor; photo?: string; dropPhoto?: boolean; hidesReading?: boolean }
  | { type: 'tellGroup'; conversationId: string; told: string }
  /** Without `writers` everybody writes. */
  | { type: 'setWriters'; conversationId: string; writers?: string[] }
  /** `photo` in base64. Without it the picture is taken away. */
  | { type: 'setGroupPhoto'; conversationId: string; photo?: string }
  | { type: 'stopInGroup'; conversationId: string; agentId: string; stopped: boolean }
  | { type: 'showApart'; id: string }
  | { type: 'dropApart'; id: string }
  | { type: 'readers'; conversationId: string; messageId: string }
  | { type: 'sumUpMissed'; conversationId: string }
  | { type: 'away' }
  | { type: 'goAway'; until: number; delegate?: string; routines: boolean }
  | { type: 'comeBack' }
  | { type: 'answerStandIn'; person: string; accept: boolean }
  | { type: 'answerFor'; approvalId: string; allow: boolean }
  | { type: 'wholeFile'; conversationId: string; path: string }
  /** `way` is the step of a flow to go to, where the person has to choose. */
  /** `why` goes with a no. A yes said `together` counts only for a request that may be answered so. */
  | { type: 'answer'; approvalId: string; answer: Answer; text?: string; way?: number; why?: string; together?: true }
  | { type: 'standing' }
  /** Without `key`, all of them. */
  | { type: 'takeBack'; key?: string }
  | { type: 'requestWaits' }
  | { type: 'setRequestWaits'; lasts: number; mail: boolean }
  | { type: 'answerCode'; approvalId: string }
  /** Where the person is, told by their browser to the request that asked. */
  | { type: 'shareLocation'; approvalId: string; latitude: number; longitude: number }
  /** The latest requests already answered or expired, newest first. */
  | { type: 'answered' }
  /** What the app of a phone did with an ask about its alarms. */
  | { type: 'alarmDone'; id: string; problem?: AlarmProblem; alarms?: Alarm[] }
  /** What is written in the form of a request goes to the page, never to the conversation. */
  | { type: 'writeSignIn'; approvalId: string; user: string; password: string; keep: boolean }
  /** The yes to a purchase, with the code on the back of the card, which is not kept. */
  | { type: 'writePayment'; approvalId: string; code: string }
  | BrowserQuestion
  | KeptQuestion
  | KeptAsideQuestion
  | { type: 'home' }
  | { type: 'persona' }
  | { type: 'readyBots' }
  | { type: 'readyTeams' }
  | {
      type: 'makeTeam'
      conversationId: string
      messageId: string
      /** Absent where no folder was chosen yet: the bots go to their own. */
      projectId: string | null
      ready: ReadyTeam['key'] | null
      name: string
      greeting: string
      bots: { agentId: string; ready: null; area: string | null; name: string; role: string; instructions: string; shape: AgentShape; color: AgentColor }[]
      numbers: string[]
      meeting: boolean
      zone: string
    }
  | { type: 'linkTeam'; conversationId: string; linked: Linked; app: string | null }
  /** Makes a bot without asking about engines: a ready one, or one the person described. */
  | { type: 'addBot'; agentId: string; ready?: string; name: string; role: string; instructions: string; shape: AgentShape; color: AgentColor }
  /** The first bot of whoever asks, and the conversation where it greets them. */
  | {
      type: 'startAssistant'
      agentId: string
      conversationId: string
      messageId: string
      ready?: string
      name: string
      role: string
      instructions: string
      shape: AgentShape
      color: AgentColor
      greeting: string
    }
  | { type: 'setPersona'; persona: Persona }
  /** Tries a service of models without keeping anything. */
  | { type: 'testProvider'; id?: string; address: string; key?: string }
  /** Reads, once and keeping nothing, a service read by its key. */
  | { type: 'testConnector'; id?: string; address: string; key?: string; byKey: ByKey }
  | { type: 'readyServices' }
  /** What agents asked of one another since `since`, newest first. */
  | { type: 'handoffs'; since: number }
  | { type: 'topics'; conversationId: string }
  /** The rows under an answer that split a request. */
  | { type: 'splitRows'; conversationId: string; messageId: string }
  /** Looks tomorrow, once, at what an answer could not check. */
  | { type: 'lookAgain'; conversationId: string; messageId: string }
  /** A bot that is not in the group answers this one message, and stays out. */
  | { type: 'askOnce'; conversationId: string; agentId: string; message: NewMessage }
  /** What the person always asks the bot they only greeted. */
  | { type: 'usual'; conversationId: string }
  /** The message offered apart is answered where it was written. */
  | { type: 'answerServiceOffer'; conversationId: string; messageId: string; link: boolean }
  | { type: 'keepHere'; conversationId: string; messageId: string }
  /** The message offered apart goes to a conversation of its own, and is answered there. */
  | { type: 'separate'; conversationId: string; messageId: string; newConversationId: string }
  /** A coordinator proposes agents for `goal`. None of them exists until the person creates it. */
  | { type: 'assemble'; goal: string; engine: Engine; model: string }
  | { type: 'stopAssembly' }
  | SettingsQuestion
  | EntryQuestion
  | PlacesQuestion
  | PhoneNoticeQuestion
  | PreparingQuestion
  | CareQuestion
  | ToolQuestion
  | AiQuestion
  | GeneralQuestion
  | RoutineQuestion
  | LivePageQuestion
  | WaitQuestion
  | AutomationQuestion
  | ItemQuestion
  | CalendarQuestion
  | MailQuestion
  | OrganizeQuestion
  | FlowQuestion
  | FlowAsked
  | FlowFormQuestion
  | RunQuestion
  | MemoryQuestion
  | KnownQuestion
  | SharingQuestion
  | SkillQuestion
  /** Ends the secret the address had. */
  | { type: 'newCallAddress'; id: string }
  /** The link printed when the server started stops entering. */
  | { type: 'endLink' }
  /** A notice to who asks, to link `name` at the computer of the server. */
  | { type: 'askAtTheComputer'; name?: string; awake?: true }
  /** What the file with everything would hold. */
  | { type: 'exportPlan' }
  /** An address that downloads that file once. From outside the computer it takes the code. */
  | { type: 'export'; code?: string }
  | PeopleQuestion
  | TeamworkQuestion
  | DeskQuestion
  | FilesQuestion
  | NoticeQuestion
  | TiesQuestion

/** Ties with other systems. Each is answered with how things stand after it. */
export type TiesQuestion =
  /** The bot at a site. */
  | { type: 'siteDesk' | 'siteVisitors'; agentId: string }
  | {
      type: 'putSiteDesk'
      agentId: string
      live: boolean
      site: string
      document?: string
      dailyUsd: number
    }
  | { type: 'siteVisit'; agentId: string; visit: string }
  | { type: 'answerVisitor'; agentId: string; visit: string; text: string }
  | { type: 'telegramGroups' | 'tell' | 'removeTell' | 'localAi' | 'notesFolder' }
  | { type: 'allowTelegramGroup'; chat: string; allowed: boolean }
  /** Without a link, the one kept stays. */
  | { type: 'putTell'; link?: string; routines: boolean; flows: boolean; requests: boolean; newKey?: boolean }
  | { type: 'sendTellAgain'; id: string }
  | { type: 'whyNotConnected'; id: string; address?: string }
  | { type: 'dismissLocalAi'; address: string }
  | { type: 'setNotesFolder'; folder?: string }

export type SiteDesk = {
  desk: { live: boolean; site: string; document: string | null; dailyUsd: number } | null
  /** The address of the window. Absent until the server is reached from the web. */
  window: string | null
  /** Whether the engine of the bot lets it face strangers. */
  able: boolean
}
export type Visiting = {
  id: string
  startedAt: number
  saidAt: number
  wantsPerson: boolean
  /** The last thing the visitor wrote. */
  last: string
  answered: boolean
}
export type SiteLine = { who: 'visitor' | 'bot' | 'person'; text: string; at: number }
export type TelegramGroup = { chat: string; title: string; allowed: boolean }
export type TellCall = {
  id: string
  kind: 'routine' | 'flow' | 'request'
  name: string
  result: 'done' | 'failed' | 'allowed' | 'refused'
  at: number
  state: 'waiting' | 'sent' | 'failed'
  tries: number
}
export type Tell = {
  telling: { host: string; routines: boolean; flows: boolean; requests: boolean } | null
  calls: TellCall[]
  /** The key that signs the calls, shown this once. */
  key: string | null
}
export type LocalAi = { name: string; address: string; models: string[] }
export type WhyNot =
  | 'working'
  | 'noName'
  | 'closed'
  | 'slow'
  | 'certificate'
  | 'unreachable'
  | 'key'
  | 'signIn'
  | 'missing'
  | 'failing'
  | 'notAnApp'
  | 'program'
export type NotesFolder = { folder: string | null; readable: boolean; notes: number; found: string[] }

/** What is inside a conversation, and what a bot keeps of itself there. */
export type InsideQuestion =
  /** The skills and apps a message to these bots may ask for. */
  | { type: 'offered'; agentIds: string[] }
  | { type: 'room' | 'summarizeNow' | 'pins'; conversationId: string }
  | { type: 'conversationSummary'; conversationId: string }
  | { type: 'subjectNotes'; conversationId: string }
  | { type: 'vote'; conversationId: string; voteId: string }
  | { type: 'putVote'; conversationId: string; messageId: string; id: string; question: string; options: string[]; several: boolean; secret: boolean; endsAt: number }
  | { type: 'castVote'; conversationId: string; voteId: string; choices: number[] }
  | { type: 'pagePicture'; conversationId: string; messageId: string }
  | { type: 'putConversationSummary' | 'putSubjectNotes'; conversationId: string; text: string }
  | { type: 'pin'; conversationId: string; messageId: string; pinned: boolean }
  /** Answered when the bot has answered. `id` is what the screen knows the question by. */
  | { type: 'askApart'; id: string; conversationId: string; text: string }
  /** The question apart and its answer go into the conversation. */
  | { type: 'keepApart'; id: string }
  | { type: 'botRules'; agentId: string }
  | { type: 'setBotFolders'; agentId: string; folders: string[] }
  | { type: 'noticeChoices' }
  /** `exception` keeps `all` as a choice of its own, which holds whatever the channels say. */
  | { type: 'setNoticeChoice'; agentId: string; about: NoticeAbout; exception?: boolean }
  | { type: 'tables'; agentId: string }
  | { type: 'table' | 'removeTable'; id: string }
  | { type: 'putTable'; id: string; agentId: string; name: string; columns: Column[] }
  /** Values by the place of their columns. Without an id the row is new. */
  | { type: 'putRows'; tableId: string; rows: { id?: number; values: [number, Cell][] }[] }
  | { type: 'removeRows'; tableId: string; ids: number[] }
  | { type: 'tableCsv'; id: string; language: Language }
  /** What the page of the bot changes too; the conversation it was changed in says so. */
  | { type: 'setModel'; agentId: string; engine: Engine; model: string; effort?: string; conversationId?: string }

export type Offered = {
  skills: Pick<SkillCard, 'id' | 'name' | 'about' | 'icon' | 'color'>[]
  apps: Picked[]
}
/** How much of what a bot reads at once is taken, in its own units. `memory` and `files` are estimates. */
export type Room = { agentId: string; used: number; window: number; memory: number; files: number; summarizes: boolean }
/** `by` is which person wrote it, when it was not a bot nor the owner. */
export type Pin = { messageId: string; agentId?: string; by?: string; at: number; text: string }
/** What a person is told of one bot. A request for permission is told all the same. */
export type NoticeAbout = 'all' | 'waiting' | 'nothing'
/** `folders` is empty when the bot sees every one. */
export type BotRules = { folders: string[]; about: NoticeAbout }
/** A bot told of in its own way. `until` is when it ends by itself. */
export type NoticeChoice = { agentId: string; about: NoticeAbout; until?: number }
export type ColumnKind = 'text' | 'number' | 'money' | 'date' | 'yesno'
export type Column = { name: string; kind: ColumnKind; currency?: string }
/** Money in whole cents, a date as `YYYY-MM-DD`. */
export type Cell = string | number | boolean | null
export type BotTable = { id: string; agentId: string; name: string; columns: Column[]; changedAt: number; rows: number }
export type TableRow = { id: number; cells: Cell[] }

/** The owner's alone. Each is answered with how the people stand after it, or with a link. */
/** About the other tools. All are answered with how they stand. */
export type ToolQuestion =
  /** When `look`, those not signed in are asked again and newer versions are looked for. */
  | { type: 'tools'; look?: boolean }
  | { type: 'installTool' | 'updateTool' | 'removeTool'; id: string }
  /** Stops the installation that runs, or puts away one that failed. */
  | { type: 'stopInstalling' }
  /** What a new bot answers with. */
  | { type: 'setNewBot'; engine: Engine; model: string }

export type ToolInfo = {
  id: string
  name: string
  version?: string
  signedIn?: true
  /** It changed something without asking, and now only reads, or runs only where it is held. */
  unasked?: true
  newer?: { version: string; bytes?: number; summed: boolean }
  /** Of a tool of the person. */
  command?: string
  /** It is not signed in, and may be from the screen, on the page of its maker. */
  signIn?: true
  licence?: string
  from?: string
}

export type ToolOffer = { id: string; name: string; licence: string; from: string; bytes: number }

export type Installation = {
  id: string
  name: string
  done: number
  total?: number
  /** `wait` is for who is answering to end. */
  step: 'download' | 'wait' | 'check'
  /** `blocked` is by the system or an antivirus, which did not let the file be written. */
  failed?: 'network' | 'checksum' | 'disk' | 'broken' | 'blocked'
}

export type ToolsStatus = {
  added: ToolInfo[]
  offers: ToolOffer[]
  installing?: Installation
  /** Claude Code and Codex, of which a newer version is out. */
  programs: { engine: CliEngine; newer: string }[]
}

export type TeamworkQuestion =
  | { type: 'taskTeam'; id: string }
  | { type: 'joinTask'; id: string; who: string; bot: boolean }
  | { type: 'leaveTask' | 'leadTask'; id: string; who: string }
  | { type: 'finishPart'; id: string; who: string; done: boolean }
  | { type: 'deliver'; id: string; text: string; documents: string[] }
  | { type: 'judge'; delivery: string; approved: boolean; why: string }
  | { type: 'peopleUse' }
  | { type: 'setPersonLimit'; id: string; limitUsd?: number }

export type PeopleQuestion =
  | { type: 'people' }
  /** With `places` and `endsAt`, a link for that many people. */
  | { type: 'invite'; label: string; role: Role; conversationId?: string; places?: number; endsAt?: number; asks?: boolean }
  | { type: 'answerJoin'; id: string; yes: boolean }
  /** Another link for an invitation that waits, which ends the older one. */
  | { type: 'inviteLink'; id: string }
  | { type: 'removeInvite'; id: string }
  | { type: 'setRole'; id: string; role: Role; roleId?: string }
  /** Makes or changes a role with a name. Who has it is held to it at once. */
  | { type: 'putRole'; named: NamedRole }
  | { type: 'removeRole'; id: string }
  | { type: 'botPeople'; agentId: string }
  | ({ type: 'setBotPeople'; agentId: string } & Pick<BotPeople, 'audience' | 'people'>)
  /** What the person asking divides with the house. */
  | { type: 'shares' }
  | { type: 'setShare'; share: Share; on: boolean }
  | { type: 'removePerson'; id: string }
  /** The name of who asks. */
  | { type: 'rename'; name: string }

/** About the terminals and the preview of the project of the tab. */
export type DeskQuestion =
  | { type: 'terminals' }
  | { type: 'openTerminal'; cols: number; rows: number }
  | { type: 'resizeTerminal'; id: string; cols: number; rows: number }
  | { type: 'closeTerminal'; id: string }
  | { type: 'previewPorts' }
  /** Answered with an address that shows that path of the app, good once. */
  | { type: 'openPreview'; port: number; path: string }

/** About the saved groups and the folders of conversations. The workspace tells what came of it. */
export type OrganizeQuestion =
  /** Creates or changes a saved group of a project. */
  | ({ type: 'putGroup' } & Group)
  | { type: 'removeGroup'; id: string }
  | ({ type: 'putFolder' } & ConversationFolder)
  | { type: 'removeFolder'; id: string }
  /** Without a folder, the conversation is left loose. */
  | { type: 'moveConversation'; conversationId: string; folderId?: string }

/** Each of these is answered with the flows of the project as they stand after it. */
export type FlowQuestion =
  | { type: 'flows' }
  | { type: 'putFlow'; id: string; name: string; steps: PathStep[]; onFail?: OnFail }
  | { type: 'acceptFlow'; id: string }
  | { type: 'removeFlow'; id: string }
  | { type: 'pauseFlow'; id: string; paused: boolean }
  /** Saves again what a version held. */
  | { type: 'restoreFlow'; id: string; number: number }

/** About a run of a flow, which the workspace tells. */
export type RunQuestion =
  /** Runs it with what is asked, in a conversation made for it. */
  | { type: 'runFlow'; id: string; conversationId: string; message: NewMessage }
  | { type: 'stopFlow'; runId: string }
  | { type: 'mendStep'; runId: string; step: number; mend: { how: 'again' | 'skip' | 'more' } | { how: 'hand'; agentId: string } }
  | { type: 'runFlowItems'; id: string; flowId: string; source: ItemSource; atOnce: number; firstAlone: boolean }
  | { type: 'stopFlowItems'; id: string }
  | { type: 'goFlowItems'; id: string }

/** Each of these is answered with what it asks about a flow. */
export type FlowAsked = { type: 'flowSources'; flowId: string } | { type: 'flowVersions'; id: string }

/** Each of these is answered with the form of the flow as it stands after it. */
export type FlowFormQuestion =
  | { type: 'flowForm'; id: string }
  | { type: 'putFlowForm'; id: string; form: FlowFormPlan }
  /** Turns receiving on or off. */
  | { type: 'switchFlowForm'; id: string; on: boolean }
  /** Ends the link of the form and makes another. */
  | { type: 'newFlowFormLink'; id: string }

export type FormKind = 'short' | 'long' | 'number' | 'day' | 'choice' | 'picture'

/** `options` are what one of several is chosen from. */
export type FormQuestion = { label: string; kind: FormKind; required: boolean; options?: string[] }

/** What the person decides of the form of a flow. `perDay`: arrivals a day, at most. */
export type FlowFormPlan = { title: string; line: string; questions: FormQuestion[]; perDay: number }

/** `form` is absent while the flow has none. `linkable`: people of other machines reach the program. */
export type FlowForm = { flowId: string; form?: FlowFormPlan; receiving: boolean; link?: string; linkable: boolean }

/** What a form brought, on the message that opens its run. `agentId` is the bot of the first step. */
export type ArrivedForm = { title: string; from?: string; agentId: string; answers: { label: string; kind: FormKind; value: string }[] }

/** How a thing comes again. Weekdays go from 1, Monday, and `monthDay` past the end of a month is its last. */
export type Repeat = {
  every: 'day' | 'week' | 'month' | 'year'
  weekdays?: number[]
  monthDay?: number
  month?: number
  /** `HH:MM`, more than one a day. */
  times?: string[]
  /** The last day, `YYYY-MM-DD`. */
  until?: string
}

/** A thing of the assistant: a task, a bill, a medicine and the rest, one `kind` each. */
export type Item = {
  id: string
  kind: string
  /** Absent: everybody's. */
  owner?: string
  /** Empty when in none. */
  list: string
  title: string
  text: string
  /** The fields of its kind. A sealed one shows only `{ ends }`. */
  data: Record<string, unknown>
  /** `YYYY-MM-DD` in its `zone`. */
  day?: string
  /** Only when it has an hour. */
  dueAt?: number
  zone: string
  repeat?: Repeat
  remindAt?: number
  insist: boolean
  /** Who the bot calls when its time comes. */
  ring?: string
  doneAt?: number
  version: number
  /** A person, or the name of an agent. */
  madeBy: string
  conversationId?: string
  createdAt: number
  changedAt: number
  /** Of a task: where it stands on the board, and in which order there. */
  stage?: Stage
  agentId?: string
  position?: string
  progress?: Progress
  /** Why the agent's work did not finish it. */
  reason?: string
  priority?: Priority
  /** The task this one is a part of, and the part of it that it waits for. */
  parent?: string
  waitsFor?: string
  /** A part a bot suggested and the person has not taken yet. */
  proposed?: boolean
}

export type Stage = 'todo' | 'doing' | 'waiting' | 'done'

export type Progress = { done: number; total: number }

export type Priority = 'low' | 'normal' | 'urgent'

/** What one bot did in a time. What is absent is not known yet. */
export type BotPerformance = {
  agentId: string
  delivered: number
  /** Of those delivered, the ones that had a day, and the ones delivered by it. */
  withDay: number
  inTime: number
  redone: number
  millis?: number
  costUsd?: number
  estimated: boolean
  line: number
}

/** One bot with too much in hand, and another that can take some of it. */
export type Advice = { busy: string; free: string; late: number; withDay: number; line: number; freeLine: number }

export type Performance = {
  from: number
  bots: BotPerformance[]
  /** Deliveries of each day of the time, from its first. */
  days: number[]
  today: number
  before: number
  advice?: Advice
}

/** A thing as it is written: what is left out stays as it was. */
export type ItemInput = {
  id?: string
  /** Needed for a new one. */
  kind?: string
  list?: string
  title?: string
  text?: string
  /** `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, empty for none. */
  date?: string
  /** `YYYY-MM-DDTHH:MM` or `none`. */
  remind?: string
  repeat?: 'daily' | 'weekly' | 'monthly' | 'yearly' | 'none'
  weekdays?: number[]
  insist?: boolean
  /** The bot calls whoever says so, at its time. */
  ring?: boolean
  everybody?: boolean
  stage?: Stage
  /** The name of who does it, or `none`. */
  agent?: string
  progress?: Progress
  priority?: Priority
  /** Of a new part: the task it is a part of. */
  partOf?: string
  /** Of a part: the part it waits for, or empty for none. */
  waitsFor?: string
  /** `false` takes a part a bot suggested. */
  proposed?: boolean
  /** A null field is removed. */
  data?: Record<string, unknown>
  /** The one it was written from, 0 for a new one with an id of the tab. */
  version?: number
}

/** One change of a thing. `before` is absent when it made the thing. */
export type ItemChange = { version: number; before?: Item; at: number; by: string; conversationId?: string }

/** When a person is not to be disturbed: from an hour to another, on the days it begins (1 is Monday). No day: never. */
export type Quiet = { from: string; to: string; zone: string; days: number[] }

/** What was spent in one currency in a month, and the month before. Currencies are never added together. */
export type MoneyMonth = {
  currency: string
  /** In cents, as every amount here. */
  total: number
  before: number
  /** `[category, amount]`, the largest first; '' is the ones without. */
  categories: [string, number][]
}

export type Subscriptions = { currency: string; monthly: number; count: number; unused: number }

export type Money = { months: MoneyMonth[]; last: Item[]; subscriptions: Subscriptions[] }

/** How many things of a kind a list holds. */
export type KindCount = { kind: string; list: string; open: number; total: number; everybody: boolean }

/** One change of a list, told by what it did. Only the latest of a thing can be undone. */
export type ListChange = { id: string; title: string; what: 'added' | 'done' | 'undone' | 'removed' | 'changed'; at: number; by: string; latest: boolean }

export type ItemQuestion =
  | { type: 'items'; kind?: string; list?: string; text?: string; from?: string; to?: string; done?: boolean; stage?: Stage; agentId?: string; doneSince?: number; parts?: boolean; page?: number }
  | { type: 'saveItem'; item: ItemInput }
  /** Puts a card in a stage, above `before` or at the end. */
  | { type: 'moveItem'; id: string; stage: Stage; before?: string }
  /** Gives a task to its agent, in a new conversation. */
  | { type: 'startItem'; id: string }
  /** Says what a row that never began was missing, and begins it. */
  | { type: 'answerRow'; id: string; text: string }
  /** `at` says which dose of a medicine, `HH:MM`. */
  | { type: 'finishItem'; id: string; done: boolean; at?: string }
  /** How the bots did this week or month, only those of the team of a group when given. */
  | { type: 'performance'; period: 'week' | 'month'; conversationId?: string }
  /** What was spent in a month, `YYYY-MM`, and what is paid every month. */
  | { type: 'money'; month: string }
  | { type: 'itemLists' }
  | { type: 'itemChanges'; kind: string; list: string }
  /** Renames a list, says who sees it or removes it, with all it holds. */
  | { type: 'changeList'; list: string; to?: string; everybody?: boolean; remove?: boolean }
  | { type: 'removeItem'; id: string }
  /** Takes back the latest change of it. */
  | { type: 'undoItem'; id: string }
  | { type: 'itemHistory'; id: string }
  /** Takes back what a bot changed. Answered with how it is now when somebody changed it since. */
  | { type: 'undoAdjustment'; id: string }
  | { type: 'trust'; agentId: string }
  | { type: 'setTrust'; agentId: string; trust: Trust }
  | { type: 'payAlone'; agentId: string }
  /** Without a choice, it is turned off. Without a code, the one kept stays. */
  | { type: 'setPayAlone'; agentId: string; choice?: PayChoice & { code?: string } }
  | { type: 'appTools'; agentId: string; connectorId: string }
  | { type: 'rules' }
  | { type: 'addRule'; text: string }
  | { type: 'removeRule'; id: string }
  /** The other computers of the account, and how the move of this one stands. */
  | { type: 'accountServers' }
  /** How the computer of this name stands, before moving to it. */
  | { type: 'moveTarget'; server: string }
  /** Moves everything there. `replace` writes over what it already has. */
  | { type: 'moveTo'; server: string; replace: boolean }
  /** Gives up a move, or goes back from one: this computer works again. */
  | { type: 'moveBack' }
  /** The line that installs the program on a new server, already of this account. */
  | { type: 'serverInvite' }
  /** The other servers the person keeps. */
  | { type: 'keptServers' }
  /** Keeps one, or changes the one of this id. */
  | { type: 'keepServer'; id?: string; name: string; address: string }
  | { type: 'forgetServer'; id: string }
  /** What the bots did for the person, of one of them or of all. */
  | { type: 'deeds'; agentId?: string }
  | { type: 'undoDeed'; id: string }
  /** Ends every visit of help at once. */
  | { type: 'endVisit' }
  | { type: 'writeFrom'; what: 'routine' | 'automation'; sentence: string }
  /** What a sealed field holds, asked for on purpose. */
  | { type: 'revealItemField'; id: string; field: string }
  /** Reads the quiet hours of the person, or sets them when `set` is given. */
  | { type: 'quiet'; set?: Quiet }
  /** Changes the person's own way when `set` is given. The answer is until when they are not to be disturbed. */
  | { type: 'way'; set?: OwnWayChange }
  /** Reads whether the main bot offers help, or sets it when `set` is given. */
  | { type: 'offering'; set?: Offering }
  /** `id` of an offer, or `key` of an app that stopped. */
  | { type: 'answerOffer'; id: string; yes: boolean }

/** How the bots go about their work, as picked for the whole installation. */
export type Pace = {
  /** How many work at the same time. Null: what the computer can take. */
  atOnce: number | null
  planFirst: boolean
  learns: boolean
  outsideOnTouch: boolean
  /** The simplest requests are done without any bot. */
  shortcuts: boolean
}

export type FileUse = 'none' | 'read' | 'careful' | 'ask' | 'act'

/** What a bot has, of what has a default for all of them. */
export type BotWays = { account: { engine: Engine; model: string }; web: boolean; files: FileUse }

/** One thing of a bot and what it is to be. */
export type BotWay =
  | { way: 'account'; value: BotWays['account'] }
  | { way: 'web'; value: boolean }
  | { way: 'files'; value: FileUse }

export type BotDefaults = {
  current: BotWays
  /** How many bots have the same as the default, thing by thing. */
  follow: Record<BotWay['way'], number>
  bots: ({ agentId: string } & BotWays)[]
  canUndo: boolean
}

export type ProgramState = {
  version: string
  /** A newer one, when there is one. */
  latest?: string
  lookedAt?: number
  selfUpdate: boolean
  /** Changed with the image of its container, not by itself. */
  contained: boolean
  /** A package of the system installed it: a newer one is opened in the system's installer. */
  packaged?: boolean
  busy?: 'looking' | 'updating' | 'restarting'
  problem?: 'unreachable' | 'checksum' | 'start' | 'write' | 'installer'
  /** Taken only between 2:00 and 5:00 of the house. */
  atNight: boolean
  /** The versions still being tried are taken too. */
  test: boolean
  /** What changed in the newer one when there is one, and otherwise in the one that runs. */
  changes?: { version: string; pt: ChangeNote[]; en: ChangeNote[] }
  /** A version that was shown and was stopped before being taken. */
  stopped?: string
  /** The newer version that did not do well and was gone back from. */
  wentBack?: { version: string; apartSince?: number }
}

/** One thing a version brought, in the words the release was signed with. */
export type ChangeNote = {
  icon: 'bell' | 'calendar' | 'chat' | 'clock' | 'file' | 'folder' | 'globe' | 'image' | 'lock' | 'mail' | 'mic' | 'phone' | 'shield' | 'users' | 'other'
  title: string
  text: string
}

/** A program a bot started that is still running. */
export type RunningProgram = { pid: number; agentId?: string; seconds: number; command: string }

/** What the server says once a day, while it is on: nothing that tells whose it is. */
export type UsageSignal = {
  version: string
  system: 'linux' | 'windows' | 'macos' | 'docker'
  first: { day: boolean; week: boolean; month: boolean; ever: boolean }
}

export type UsageMap = {
  on: boolean
  /** The last one that was taken. */
  sentAt?: number
  next: UsageSignal
}

/** The general settings. All but the clock are only told to who takes care of the installation. */
export type General = {
  time: { fixed?: string; zone?: string }
  program?: ProgramState
  pace?: Pace & { automatic: number }
  defaults?: BotDefaults
  /** The bots at work, which a restart waits for. */
  atWork?: { agentId: string; title: string }[]
  running?: RunningProgram[]
  /** Absent while there is nowhere to tell that the server exists. */
  map?: UsageMap
}

/** Each of these is answered with the general settings as they stand after it. */
export type GeneralQuestion =
  | { type: 'general' }
  | { type: 'setPace'; pace: Pace }
  /** Null follows the browser. */
  | { type: 'setTimeZone'; zone: string | null }
  | { type: 'lookProgram' }
  | { type: 'updateProgram' }
  /** Ten minutes more before a restart that was warned about, asked by anyone who is there. */
  | { type: 'postponeRestart' }
  | { type: 'setSelfUpdate'; on: boolean }
  | { type: 'setUpdates'; atNight: boolean; test: boolean }
  | { type: 'setUsageMap'; on: boolean }
  /** With nothing written, the server goes back to the name of its computer. */
  | { type: 'setServerName'; name: string }
  | { type: 'setBotsPaused'; paused: boolean }
  | { type: 'restart'; atOnce: boolean }
  | { type: 'stopProgram'; pid: number }
  | ({ type: 'setBotDefault'; agents: string[] } & BotWay)
  | { type: 'undoBotDefault' }

/** Each of these is answered with the routines of the project as they stand after it. */
export type RoutineQuestion =
  | { type: 'routines' }
  | { type: 'putRoutine'; routine: RoutinePlan }
  | { type: 'removeRoutine'; id: string }
  | { type: 'runRoutine'; id: string }
  /** What the person says of what a routine learned: with `keep` that they saw it, without that its bot is to do it again. */
  | { type: 'answerRecipe'; id: string; keep: boolean }
  /** `first` and `chosen` are `YYYY-MM-DD`, days cut by `zone`; at most 62 `days`. */
  | { type: 'routineCalendar'; first: string; days: number; chosen: string; zone: string }
  | { type: 'routineCalls'; id: string }
  | { type: 'routineFolders'; change: FolderChange }

/** One who heard "not yet" and is to be told when that changes. */
export type Waiting = {
  id: string
  conversationId: string
  who: string
  way: 'mail' | 'chat' | 'hand'
  /** An e-mail address, for that way. */
  address: string
  what: string
  /** The message ready, once a request holds it. */
  words: string
  until: number
}

/** What the bots left for later, and the answer to whether to keep the routines on. */
export type WaitQuestion =
  | { type: 'waits' }
  | { type: 'cancelWait'; id: string }
  | { type: 'keepRoutines'; keep: boolean }
  /** Who the bot was left to tell of this person, after dropping one. */
  | { type: 'whoWaits'; agentId: string; drop?: string }
  /** The messages a request holds, after what the person rewrote. */
  | { type: 'readyMessages'; approvalId: string; texts?: { id: string; text: string }[] }

/** Each of these but the test is answered with the automations as they stand after it. */
export type AutomationQuestion =
  | { type: 'automations' }
  | { type: 'automationFolders'; change: FolderChange }
  | { type: 'putAutomation'; automation: AutomationPlan }
  | { type: 'setAutomation'; id: string; on: boolean }
  | { type: 'removeAutomation'; id: string }
  /** Says in a conversation made for it what it would do, changing nothing. */
  | { type: 'testAutomation'; automation: AutomationPlan; conversationId: string }
  | { type: 'automationPast'; automation: AutomationPlan }
  | { type: 'automationRuns'; id: string }
  /** Takes one run back, once, and is answered with what stayed. */
  | { type: 'undoRun'; id: string; run: number }

/** About the skills of the team. */
/** One of the files the person chose, by its path inside what they chose. */
export type BotSource = { path: string; text: string }
/** Why nothing of what was chosen can be brought. */
export type FileProblem = 'notOurs' | 'newer' | 'broken' | 'tooBig' | 'tooMany' | 'invalid'
export type ShownSkill = { name: string; about: string; text: string; files: string[] }
/** A routine, which has times, or an automation, which has what sets it off. */
export type ShownTask = { name: string; when?: When; event?: string; tasks: string[] }
export type ShownBot = {
  name: string
  role: string
  shape: AgentShape
  color: AgentColor
  /** The way of talking, whole. */
  way: string
  skills: ShownSkill[]
  routines: ShownTask[]
  automations: ShownTask[]
}
/** What the chosen files bring, whole, and nothing of it kept yet. */
export type BotsRead = {
  problem?: FileProblem
  bots: ShownBot[]
  /** Skills of nobody. */
  skills: ShownSkill[]
  /** What another program kept about the person, as text. */
  memories: string
  /** What the files have that the program does not know and leaves out. */
  ignored: string[]
  /** Letters that show nothing were found: they are marked, and do not come. */
  hidden: boolean
  long: boolean
}
export type BotDownload = { name: string; text: string; skills: number; tasks: number }
/** A proposal of skill from an answer. */
export type LearnedSkill = { name: string; about: string; steps: string[] }

export type SkillFinding = { id: string; kind: 'unused' | 'orphan' | 'similar'; skillId: string; otherId?: string }
export type JoinedSkill = { name: string; about: string; text: string; version: number }
export type SkillVerdict = { verdict: 'remove' } | { verdict: 'keep' } | ({ verdict: 'join' } & JoinedSkill)

/** Taking a bot elsewhere, receiving one and learning from an answer. */
export type SharingQuestion =
  /** `skills` and `tasks` say what goes along. */
  | { type: 'botFile'; agentIds: string[]; skills: boolean; tasks: boolean }
  | { type: 'duplicateBot'; agentId: string; newId: string; skills: boolean; tasks: boolean }
  | { type: 'readBots'; files: BotSource[] }
  /** `chosen` counts over the bots first and then the skills of nobody. `agentId` is of the first bot, and `ready` names the ready thing it is. */
  | { type: 'acceptBots'; files: BotSource[]; chosen: number[]; agentId: string; ready?: string }
  | { type: 'learnFrom'; conversationId: string; messageId: string }

export type SkillQuestion =
  | { type: 'skills' }
  | { type: 'skill'; id: string }
  /** `answers`: the suggestion the person accepts with it. */
  | { type: 'putSkill'; skill: SkillDraft; answers?: string }
  | { type: 'removeSkill'; id: string }
  | { type: 'skillVersions'; id: string }
  | { type: 'restoreSkillVersion'; id: string; version: number }
  | { type: 'refuseSkillProposal'; id: string }
  | { type: 'skillFindings' }
  /** Asks a model once to write the two skills of a finding as one. Nothing is kept. */
  | { type: 'joinSkills'; id: string }
  | { type: 'answerSkillFinding'; id: string; answer: SkillVerdict }
  | { type: 'skillFolder'; path: string }
  /** Keeps the files that come with the skill of one of those folders. */
  | { type: 'skillFolderFiles'; path: string }
  | { type: 'skillExamples'; skillId: string }
  /** `conversationId` is where it was asked; absent for one that was written. */
  | { type: 'keepExample'; id: string; skillId: string; conversationId?: string; asked: string }
  | { type: 'removeExample'; id: string }
  /** What trying a suggested change would cost. Nothing is asked of a model. */
  | { type: 'proofCost'; proposalId: string }
  /** Answers the examples with the skill as it is and as suggested. Nothing is changed. */
  | { type: 'proveSkill'; proposalId: string }

export type MemoryQuestion =
  | { type: 'memory' }
  | { type: 'memoryPage'; id: string }
  /** `version` is the one it was written from, 0 for a new page. */
  | { type: 'putMemoryPage'; page: Pick<MemoryPage, 'id' | 'folder' | 'title' | 'text' | 'version'> }
  | { type: 'removeMemoryPage'; id: string }
  | { type: 'memoryVersions'; id: string }
  | { type: 'restoreMemoryVersion'; id: string; version: number }
  | { type: 'searchMemory'; text: string }
  | { type: 'memoryNotes'; agentId: string }
  | { type: 'removeMemoryNote'; id: string }
  /** `text` is what the person chose instead of what was proposed, `everyone` that every bot is told. */
  | { type: 'answerProposal'; id: string; keep: boolean; text?: string; everyone?: boolean }

/** About what is known of the person and what they keep, all theirs alone. */
export type KnownQuestion =
  /** The ones of the tab's project that keep nothing and are still open. */
  | { type: 'privateConversations' }
  /** A page of 100 sentences, or of the archive. */
  | { type: 'facts'; archived?: boolean; page?: number }
  | { type: 'correctFact'; id: string; text: string; subject?: FactSubject; until?: string }
  | { type: 'restoreFact'; id: string }
  | { type: 'pinFact'; id: string; pinned: boolean }
  | { type: 'confirmFact'; id: string }
  | { type: 'factHistory'; id: string }
  /** Answered with how many sentences wait to be reviewed. */
  | { type: 'importMemory'; text: string }
  | { type: 'answerImports'; keep: boolean }
  | { type: 'memoryFindings' }
  /** `join` takes the suggestion, `one` or `other` the one that holds. */
  | { type: 'answerFinding'; id: string; verdict: 'join' | 'one' | 'other' | 'neither' }
  | { type: 'setTidying'; every: TidyEvery }
  | { type: 'keepDocument'; attachmentId: string; title?: string }
  | { type: 'documentFiles' }

/** A password kept for a site. Its value never comes back. */
export type SitePassword = {
  id: string
  /** Scheme, host and port. */
  site: string
  user: string
  /** The bots that may use it. */
  agentIds: string[]
  /** The key of an authenticator app is kept; the key itself never comes back. */
  hasKey: boolean
  /** The code that comes by e-mail is read. */
  byMail: boolean
  /** Each use waits for the person's yes. */
  askEach: boolean
  /** The last time a bot wrote it: who and where are absent once gone. */
  used?: { at: number; bot?: string; conversation?: string }
}

/** What may be shown of the card. */
/** In cents of its currency; a ceiling absent is none. */
export type Ceilings = { currency: string; eachLimit?: number; dayLimit?: number }
export type CardKept = Ceilings & { holder: string; expiry: string; tail: string }

/** The plain details of a person, put into forms. */
export type PersonalData = { name: string; phone: string; email: string; street: string; city: string; region: string; postcode: string }

/** A digital certificate kept. Its key never comes back. */
export type Certificate = {
  id: string
  name: string
  holder: 'person' | 'company' | 'other'
  /** The CPF or CNPJ partly covered, empty when the certificate tells none. */
  number: string
  until: number
  /** The bots that may ask to use it. */
  agentIds: string[]
  /** The last entry a yes let in. */
  used?: { at: number; site: string; bot?: string }
}
/** Why a file was not kept. */
export type DigitalCertificateProblem = 'tooBig' | 'wrongPassword' | 'noKey' | 'protection' | 'unreadable' | 'expired'

/** What a person keeps to be written into pages. */
export type Kept = { sites: SitePassword[]; card?: CardKept; details: PersonalData; hidden: string[]; certificates?: Certificate[]; certificateProblem?: DigitalCertificateProblem }

/** One password read from the file of a browser. */
export type Brought = { site: string; user: string; password: string }

/** Each of these is answered with what the person keeps after it. */
export type KeptQuestion =
  | { type: 'keptForPages' }
  /** Without a password, the one there is stays; so does the key, which an empty one takes away. */
  | { type: 'putSitePassword'; id: string; site: string; user: string; password?: string; agentIds: string[]; codeKey?: string; byMail?: boolean; askEach?: boolean }
  | { type: 'removeSitePassword'; id: string }
  /** The file in base64. Without one, only who may use the certificate changes. */
  | { type: 'putCertificate'; id: string; file?: string; password?: string; agentIds: string[] }
  | { type: 'removeCertificate'; id: string }
  | { type: 'importSitePasswords'; entries: Brought[] }
  | { type: 'putCard'; number: string; holder: string; expiry: string }
  | { type: 'removeCard' }
  | ({ type: 'setCardCeilings' } & Ceilings)
  | { type: 'setHiddenWord'; word: string; hide: boolean }
  | { type: 'putPersonalData'; data: PersonalData }

/** Each of these is answered with how the settings stand after it. */
export type SettingsQuestion =
  | { type: 'settings' }
  /** Whether links are looked at for their cards. */
  | { type: 'setLinkCards'; on: boolean }
  | { type: 'setLargestFile'; bytes: number }
  | { type: 'setDailyBackup'; on: boolean }
  /** Without a key, removes the one there is. */
  | { type: 'setKey'; engine: CliEngine; key?: string }
  /** Opens the login of the tool on the computer of the server; answered when it ends. */
  | { type: 'connect'; engine: CliEngine }
  /** Signs an account out with its tool's own command, once who is answering with it ended. */
  | { type: 'accountLeave'; id: string }
  /** Creates an account, or changes its name or key. Without a key keeps it, and an empty one removes it. */
  | { type: 'putAccount'; id: string; engine: CliEngine; name: string; key?: string }
  | { type: 'useAccount'; id: string }
  /** Puts an account ahead of another of its tool in the line, or at the end. */
  | { type: 'moveAccount'; id: string; before?: string }
  | { type: 'removeAccount'; id: string }
  | { type: 'setAccountChoices'; autoSwitch: boolean; autoWait: boolean }
  | { type: 'putProvider'; id: string; name: string; address: string; key?: string; models: string[] }
  | { type: 'removeProvider'; id: string }
  | { type: 'setLimit'; limitUsd?: number }
  | { type: 'setDayLimit'; limitUsd?: number }
  | { type: 'setKeptPercent'; percent: number }
  | { type: 'setSpare'; spare?: Spare; at?: number }
  /** With `byKey`, a service that is only looked at, by its key. Without it, one stays as it was. */
  | { type: 'putConnector'; id: string; name: string; address: string; key?: string; on: boolean; byKey?: ByKey; command?: string; agreed?: boolean }
  | { type: 'removeConnector'; id: string }
  | { type: 'setServiceLevels'; id: string; levels: BotLevel[] }
  | { type: 'unlinkService'; id: string }
  | { type: 'signOut'; id: string }
  | { type: 'putSecret'; id: string; name: string; value?: string; agentIds: string[] }
  | { type: 'removeSecret'; id: string }
  | { type: 'backUp' }
  | { type: 'endSession'; id: string }
  | { type: 'subscribe'; endpoint: string; p256dh: string; auth: string; language: Language }
  | { type: 'unsubscribe' }
  | { type: 'setNotices'; way: NoticeWay; kinds: NoticeKinds }
  | { type: 'setNoticeText'; on: boolean }
  /** Whether what was not read after a while is reminded in Telegram. */
  | { type: 'setRemindUnread'; on: boolean }
  | { type: 'connectTelegram'; token: string; language: Language }
  | { type: 'linkTelegram'; language: Language }
  | { type: 'newTelegramCode' }
  | { type: 'disconnectTelegram' }
  | { type: 'connectWhatsapp'; token: string; secret: string; phoneId: string; language: Language }
  | { type: 'newWhatsappCode' }
  /** Sets the number up at the service again. */
  | { type: 'retryWhatsapp' }
  | { type: 'disconnectWhatsapp' }
  | { type: 'untieChat'; way: NoticeWay }
  | { type: 'awaitChat'; way: AppChat }
  | { type: 'pickChatNumber'; way: AppChat; number: number }
  | { type: 'endChatWait'; way: AppChat }
  | { type: 'register'; provider: Registrable; values: Record<string, string>; house?: boolean; agents?: string[]; language: Language }
  | { type: 'unregister'; provider: Registrable; house?: boolean }
  | { type: 'setVaultBots'; provider: Registrable; house?: boolean; agents: string[] }
  | { type: 'setTerminal'; on: boolean; code?: string }

/** A command the screen does not wait for: what happened comes back as events. */
export type Order =
  | { type: 'open'; conversationId: string }
  | { type: 'create'; conversationId: string; agentIds: string[]; message: NewMessage; folderId?: string; keepsNothing?: boolean }
  | { type: 'send'; conversationId: string; message: NewMessage }
  /** Said to an agent without stopping it. */
  | { type: 'steer'; conversationId: string; agentId: string; message: NewMessage }
  /** Another agent answers a message the server had given to one of its choice. */
  | { type: 'reassign'; conversationId: string; messageId: string; agentId: string }
  | { type: 'stop' | 'resume' | 'waitReset'; conversationId: string; agentId: string }
  | { type: 'renameConversation'; conversationId: string; title: string }
  | { type: 'removeConversation'; conversationId: string }
  | { type: 'removeAttachment'; conversationId: string; id: string }
  /** `sign` absent takes it back. With `say`, a 👍 on a plain question is sent as that message. */
  | { type: 'react'; conversationId: string; messageId: string; sign?: Sign; say?: NewMessage }
  /** The bot stops and is told this in the place of what it was doing. */
  | { type: 'stopAndSend'; conversationId: string; agentId: string; message: NewMessage }
  /** The person began to write: whoever is going to answer gets ready. */
  | { type: 'typing'; conversationId: string; text: string }

/** A profile of the browser of the bots. The first has all the bots that use no other. */
export type BrowserProfile = {
  id: string
  /** Empty in the first until a person names it. */
  name: string
  color: AgentColor
  owner: string
  private: boolean
  /** The other address it goes out by. */
  proxy: string | null
  proxyUser: string | null
  hasPassword: boolean
  /** The computer of the account whose internet it goes out by, in the place of an address. */
  home?: HomeChosen | null
  agentIds: string[]
}

export type HomeChosen = AccountComputer & {
  /** While it does not answer, goes out by the connection of this server. */
  orHere: boolean
}

/** A site the bots of a person are signed in to: its name and since when, never more. */
export type SignedSite = { site: string; agentIds: string[]; since: number; usedAt: number }

/** What the browsers of the bots keep of who asks, and the values covered in what a bot said. */
export type KeptAsideQuestion =
  | { type: 'signedInSites' }
  /** Without a site, every one. */
  | { type: 'leaveSite'; site?: string }
  | { type: 'visitedAddresses' }
  | { type: 'uncover'; conversationId: string; messageId: string }

/** Each of these is answered with the profiles of the browser after it. */
export type BrowserQuestion =
  | { type: 'browserProfiles' }
  | { type: 'putBrowserProfile'; id: string; name: string; color: AgentColor; private: boolean; proxy?: string; proxyUser?: string; password?: string; home?: HomeChosen; agentIds: string[] }
  | { type: 'removeBrowserProfile'; id: string }

/** Who could keep the routines of a bot that is retired, and how many there are. */
export type Retiring = { routines: number; heirs: { agentId: string; lacks: string[] }[] }

/** One thing to change of one bot, only while it still is as `from` says. */
export type BotChange =
  | { what: 'autonomy'; agentId: string; from: Autonomy; to: Autonomy }
  | { what: 'time'; agentId: string; routineId: string; from: string; to: string }

export type Command = Order | Question

type ReplyData = {
  offered: Offered
  /** `null` while the size is not known. */
  room: Room | null
  pins: Pin[]
  vote: Tally
  /** A JPEG in base64, `null` when there is none for who asks. */
  pagePicture: string | null
  /** The summary of a long conversation, `null` while there is none. */
  summary: Summary | null
  subjectNotes: string
  aside: { agentId: string; text: string }
  botRules: BotRules
  noticeChoices: NoticeChoice[]
  desk: SiteDesk
  visitors: Visiting[]
  visit: SiteLine[]
  telegramGroups: TelegramGroup[]
  tell: Tell
  localAi: LocalAi[]
  whyNot: WhyNot
  notesFolder: NotesFolder
  tables: BotTable[]
  table: { table: BotTable; rows: TableRow[] }
  csv: { name: string; text: string }
  older: Older
  folders: Folders
  projectId: string
  profile: Profile
  lines: DiffLine[]
  answered: AnsweredRequest[]
  standing: { leaves: Leave[] }
  requestWaits: RequestWaits
  answerCode: { code?: ShownCode }
  home: Home
  persona: Persona
  readyBots: ReadyBot[]
  readyTeams: ReadyTeam[]
  botDownload: BotDownload
  botsRead: BotsRead
  learnedSkill: LearnedSkill
  skillFindings: SkillFinding[]
  joinedSkill: JoinedSkill
  settings: Settings
  general: General
  places: Places
  phoneNotices: KeptPhoneNotice[]
  pairing: Pairing
  computer: Computer
  upkeep: Upkeep
  care: CareAnswers[keyof CareAnswers]
  service: ServiceReport
  ai: AiReport
  tried: TriedRead[]
  readyServices: ReadyService[]
  found: Found[]
  usage: MonthUsage
  myYear: MyYear
  accountLimits: AccountLimit[]
  browserProfiles: BrowserProfile[]
  signedSites: SignedSite[]
  visited: string[]
  uncovered: string[]
  flows: Flow[]
  flowSources: FlowSources
  flowVersions: FlowVersion[]
  flowForm: FlowForm
  routines: Routines
  routineCalendar: RoutineAgenda
  routineCalls: RoutineCall[]
  livePages: LivePageLine[]
  livePage: LivePage
  made: Made[]
  automations: Automations
  automationPast: AutomationPast
  automationRuns: RunBack[]
  runLeft: RunEntry[]
  calendars: Calendar[]
  agenda: Agenda
  calendarAddress: string
  mailAccounts: MailAccount[]
  mail: MailList
  mailMessage: MailMessage
  sources: AnswerSource[]
  mailDrafts: MailDraft[]
  mailDraft: MailDraft
  mailAwaited: MailAwaited[]
  mailFolders: MailFolders
  mailRules: MailRule[]
  mailRuleCount: number
  mailReplies: string[]
  freeBusyChoices: FreeBusyChoices
  busy: Busy[]
  waits: Wait[]
  whoWaits: Waiting[]
  items: Item[]
  item: Item
  itemHistory: ItemChange[]
  performance: Performance
  money: Money
  itemLists: KindCount[]
  itemChanges: ListChange[]
  revealed: string
  trust: Trust
  payAlone: { choice?: PayChoice | null }
  appTools: AppTool[]
  rules: Rule[]
  keptServers: KeptServer[]
  servers: AccountServers
  target: MoveTarget
  invite: ServerInvite
  deeds: Deed[]
  filledForm: FilledForm
  /** Null when the person has none. */
  quiet: Quiet | null
  /** Unix milliseconds, or null when nothing keeps quiet now. */
  way: number | null
  offering: Offering
  callAddress: CallAddress
  terminals: Terminals
  preview: PreviewPorts
  previewUrl: string
  memory: Memory
  memoryPage: MemoryPage
  versions: PageVersion[]
  memoryFound: PageFound[]
  notes: Note[]
  private: ConversationSummary[]
  facts: Fact[]
  former: Former[]
  documentFiles: KeptFile[]
  fileList: FileList
  sheet: SheetView
  cellSaved: CellSaved
  textFile: TextFile
  fileChanges: ShelfChange[]
  slides: SlidesView
  board: BoardView
  fileSharing: FileSharing
  fileLink: FileLinkState
  imported: number
  findings: Findings
  skills: Skills
  skill: Skill
  skillVersions: SkillVersion[]
  skillFolder: FoundSkill[]
  skillFiles: SkillFile[]
  skillExamples: SkillExample[]
  proofCost: ProofCost
  proved: Proved[]
  handoffs: Handoff[]
  topics: Topic[]
  splitRows: SplitRow[]
  usual: string[]
  proposals: Profile[]
  signIn: SignInNext
  people: People
  taskTeam: TaskTeam
  peopleUse: PersonUse[]
  botPeople: BotPeople
  shares: Share[]
  link: string
  exportPlan: MovePlan
  voice: VoiceStatus
  voiceOwn: VoiceOwn
  tools: ToolsStatus
  entry: AccountEntry | null
  callId: string
  notingId: string
  noted: boolean
  said: 'allowed' | 'refused' | 'needsTouch' | 'unsure'
  listening: Listening
  changedSince: string
  retiring: Retiring
  unchanged: string[]
  boardLine: string[]
  month: Month
  kept: Kept
  /** Null when there is nothing to show. */
  linkCard: LinkCard | null
  linked: LinkedNext
  leaving: Leaving
  entries: Entry[]
  ownData: OwnState
  answerReports: AnswerReport[]
  reportsOnward: boolean
  bin: BinEntry[]
  broughtBack: BroughtBack
  trials: Trial[]
  whyNotice: WhyNotice
  readers: string[]
  prepareQuestions: PrepareQuestion[]
  botTrials: BotTrials
  learnt: Learnt
  skillUsers: SkillUsers
  /** `null` when nothing is offered. */
  botOffered: BotOffered | null
  /** `null` when nobody in particular takes care of it. */
  botCarer: string | null
  noteChanges: NoteChange[]
  groupFacts: GroupFact[]
  missedLines: MissedLine[]
  standIns: Away
}

export type ReplyTo<T extends Question['type']> = T extends keyof CareAnswers
  ? CareAnswers[T]
  : T extends keyof typeof ANSWERED_IN
    ? ReplyData[(typeof ANSWERED_IN)[T]]
    : undefined

/**
 * The contract this screen speaks with the server, and the oldest one it still takes of a server.
 * The server says the same of itself in `contract.rs`. An app that says nothing speaks the first.
 */
export const CONTRACT = 1
export const LEAST_CONTRACT = 1

/** A frame from the tab. The server answers each command with a `reply` of the same `request`. */
export type TabFrame =
  /** `seq` is the last event seen of each conversation, counted in that `run` of the server. */
  | { type: 'start'; run?: string; projectId?: string; zone?: string; contract?: number; least?: number; open: { id: string; seq?: number }[]; parts?: true }
  /** The next part of the list of conversations, which comes as `listed`. */
  | { type: 'listMore'; request: number }
  | (Command & { request: number })
  /** The conversation a visible tab shows. Nothing is sent about it meanwhile. */
  /** `here`: the tab is in sight and was just touched, or went out of sight. */
  | { type: 'watching'; request: number; conversationId?: string; here?: boolean }
  /** How this browser looks, said again with each connection. */
  | { type: 'setDevice'; request: number; look: Look }

/** The way to the server. */
export interface Connection {
  start(onEvent: (event: ServerEvent) => void): void
  /** Whether nothing asked or being sent is left to be done. */
  settled?(): boolean
  /** Rejects with the reason the server gave. */
  ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>>
  open(conversationId: string): void
  /** The files go along: the agents find them when they answer. */
  create(conversationId: string, agentIds: string[], message: Message, files?: File[], folderId?: string, keepsNothing?: boolean): void
  /** Keeps a file as a document of the person, outside any conversation. */
  /** `following` tells how far a big one is and gives it up. */
  keepFile(file: File, following?: Following): Promise<Item>
  /** Keeps a file to be saved with a skill. */
  keepSkillFile(file: File): Promise<SkillFile>
  attachToMail(draft: string, file: File): Promise<MailDraft>
  /** Gives up a file on its way. */
  cancelUpload?(id: number): void
  send(conversationId: string, message: Message): void
  steer(conversationId: string, message: Message, agentId: string): void
  reassign(conversationId: string, messageId: string, agentId: string): void
  stop(conversationId: string, agentId: string): void
  /** Stops the bot at work and says this in its place. */
  stopAndSend(conversationId: string, message: Message, agentId: string): void
  /** Without `sign` the one given is taken back. */
  react(conversationId: string, messageId: string, sign?: Sign, say?: NewMessage): void
  resume(conversationId: string, agentId: string): void
  /** Lets a turn stopped by a limit go on by itself when the limit resets. */
  waitReset(conversationId: string, agentId: string): void
  rename(conversationId: string, title: string): void
  remove(conversationId: string): void
  terminal(id: string, events: TerminalEvents): Promise<TerminalLine>
  /** `open` comes with the screen of the browser, so that the first load holds nothing of it. */
  browser(conversationId: string, events: BrowserEvents, open: OpenBrowser): BrowserLine
  /** Opens the way again, after the person entered. */
  reconnect?(): void
  // Absent while the server cannot do it: the screen then does not offer it.
  typing?(conversationId: string, text: string): void
  watching?(conversationId?: string, here?: boolean): void
  device?(look: Look): void
  attach?(conversationId: string, files: File[]): void
  /** Keeps the person's photo for the background, with the colour of the menu under it. */
  keepPhoto?(photo: Blob, color: string): Promise<void>
  /** Where the photo of a person kept at `taken` is shown from. */
  faceAddress?(person: string, taken: number): string
  groupPhotoAddress?(conversationId: string, taken: number): string
  /** Where the photo kept at `taken` is shown from. */
  photoAddress?(taken: number): string
  removeAttachment?(conversationId: string, id: string): void
  /** Sends one piece of what is noted, and answers with the status of the server. Fails when it cannot be reached. */
  notePiece?(id: string, number: number, sound: Blob): Promise<number>
  /** What was said in a recording, written down. */
  hear?(recording: File, keep?: Keep): Promise<string>
  /** The samples of something that can be listened to, as they arrive. */
  sound?(of: Sound, signal: AbortSignal): Promise<ReadableStream<Uint8Array>>
  wholeFile?(conversationId: string, path: string): Promise<DiffLine[]>
  /**
   * Who takes the frames of this tab's call, until there is none. While there is one, a fallen
   * connection is tried again sooner.
   */
  onCall?(listener?: CallListener): void
  /** What the microphone of the call took: dropped while there is no connection. */
  callSound?(samples: ArrayBuffer): void
  /** What the person shows in the call, or nothing once they stop. */
  callPicture?(jpeg: Uint8Array): void
  linkQuality?(): LinkQuality
}

/** What the extension and a page of the program say to each other in its tab, to enter by the account. */
export const EXTENSION_ASKS = 'link-extension'
export const EXTENSION_ANSWERS = 'extension-code'

/** What the extension says on its own channel, `/extension`, which only its key or a code opens. */
export type ExtensionSaid =
  | { type: 'link'; code: string; contract?: number }
  | { type: 'hello'; key: string; contract?: number }
  /** Gives the tab at `url` to the bot, with what is wanted of it, in the words of the person. */
  | { type: 'give'; url: string; text: string }
  | { type: 'keep'; url: string; title: string }
  /** Learns that the person visited the page, on a site they chose, into their list `list`. */
  | { type: 'learn'; list: string; url: string; title: string }
  /** `person`: "Take over", or the tab was closed. `touched`: the person used the page. `left`: it went elsewhere. */
  | { type: 'take'; why: 'person' | 'touched' | 'left' }
  | { type: 'answer'; id: number; value: TabPage | TabDone | TabShot | TabVideo | LastPressed | null }

export type ExtensionBot = { name: string; shape: AgentShape; color: AgentColor }

export type ExtensionTold =
  | { type: 'linked'; key: string }
  /** The key or the code is not good: the extension forgets what it has. */
  | { type: 'refused' }
  | { type: 'ready'; bot: ExtensionBot | null }
  | { type: 'given'; bot: ExtensionBot; conversation: string }
  | { type: 'doing'; activity: Activity | null }
  | { type: 'ask'; id: number; wanted: TabWanted }
  | { type: 'ended' }
  | { type: 'kept' }
  | { type: 'failed'; why: 'noBot' | 'page' | 'other' }

/** What the server asks of the tab that was given. A `node` is one of the last snapshot. */
export type TabWanted =
  | { kind: 'snapshot'; styles: string[] }
  | { kind: 'click'; node: number }
  | { kind: 'type'; node: number; text: string; submit: boolean }
  | { kind: 'choose'; node: number; option: string }
  | { kind: 'press'; key: string }
  | { kind: 'scroll'; down: boolean }
  | { kind: 'back' }
  | { kind: 'open'; url: string }
  | { kind: 'last'; node: number }
  | { kind: 'picture'; hide: number[] }
  /** The script of the server that reads the video of the page, told what of it is wanted. */
  | { kind: 'video'; spec: object }

/** A node of the page, after the one that holds it, which `parent` places in the list. */
export type TabNode = {
  id: number
  parent?: number
  name: string
  /** Names and values, one after the other. */
  attributes?: string[]
  text?: string
  /** Never of a field only the person types in. */
  value?: string
  states?: ('checked' | 'disabled' | 'required' | 'expanded' | 'selected')[]
  /** The values of the styles asked for. */
  style?: string[]
  bounds?: [number, number, number, number]
}
export type TabPage = { url: string; title: string; nodes: TabNode[]; focused?: number }
export type TabDone = { done: true } | { done: false; why?: 'covered' | 'hidden' | 'secret' | 'field' | 'back' | 'gone'; options?: string[] }
/** What that script found, or the part of the sound asked for: see `crates/browser/src/video.rs`. */
export type TabVideo = { state: string }
/** A JPEG in base64, or nothing when the tab could not be pictured. */
export type TabShot = { data?: string }
/** What pressing a button would send, read by the same script the browser of a bot runs. */
export type LastPressed = { fields: [string, string][]; totals: string[]; state: string }
