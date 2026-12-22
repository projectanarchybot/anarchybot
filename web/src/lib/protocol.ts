/** What the server and the screen say to each other. The Rust side follows the same contract: change both together. */

export type AgentShape = 'domes' | 'pinwheel' | 'leaf' | 'ring'
export type AgentColor = 'orange' | 'blue' | 'green' | 'violet'
export type Engine = 'claude' | 'codex'

export type Agent = {
  id: string
  name: string
  role: string
  engine: Engine
  model: string
  shape: AgentShape
  color: AgentColor
  /** This month. */
  spentUsd?: number
  limitUsd?: number
  /** When its last turn ended. */
  freeSince?: number
  /** Still signs its old messages, but can no longer be chosen or called. */
  removed?: true
}

/** `read` changes nothing, `ask` asks before what cannot be taken back, `act` never asks. */
export type Autonomy = 'read' | 'ask' | 'act'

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
  tools: { files: boolean; commands: boolean; web: boolean; connectors: string[] }
  limitUsd?: number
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
}

export type Spend = { usedUsd: number; limitUsd: number }

export type Workspace = {
  /** Absent while there is none. */
  project?: Project
  projects: (Project & { conversations: number })[]
  /** What can be chosen for an agent. */
  models: Record<Engine, string[]>
  agents: Agent[]
  conversations: ConversationSummary[]
  spend?: Spend
  /** Agents working right now, in any conversation. */
  live: { conversationId: string; activity: Activity }[]
}

export type Step = {
  id: string
  label: string
  status: 'running' | 'done' | 'failed'
  tookMs?: number
  added?: number
  removed?: number
}

export type Answer = 'once' | 'always' | 'refuse'

export type Approval = {
  id: string
  title: string
  consequence: string
  command: string
}

export type Message = {
  id: string
  /** Absent when the person wrote it. */
  agentId?: string
  /** Unix time in milliseconds. */
  at: number
  text: string
  steps?: Step[]
  approval?: Approval
  /** Still being written. */
  open?: boolean
}

export type FailureKind = 'signedOut' | 'quotaExceeded' | 'overloaded' | 'contextFull' | 'serverStopped' | 'other'

/** What one agent is doing in a conversation. An agent with nothing to show has no activity. */
export type Activity = { agentId: string } & (
  | { state: 'working'; since: number; detail?: string; task?: string }
  | { state: 'queued'; position: number; afterAgentId?: string }
  | { state: 'waiting'; detail: string; messageId: string }
  | { state: 'done'; tookMs: number }
  | { state: 'stopped' }
  /** `message` is technical, shown only when the kind says nothing. */
  | { state: 'failed'; kind: FailureKind; message: string }
  | { state: 'limit'; usedUsd: number; limitUsd: number }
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

export type Attachment = { id: string; name: string; bytes: number; kind: 'image' | 'text' | 'other' }

/** What one file may weigh. The server holds to the same. */
export const LARGEST_FILE = 25 * 1024 * 1024

export type UploadRefusal = 'tooBig' | 'full' | 'noSession' | 'noSpace' | 'failed'

/** A file on its way to the server, as this tab sees it. */
export type Upload = { id: number; name: string; bytes: number; sent: number; refusal?: UploadRefusal; done?: true }

export type Conversation = {
  id: string
  title: string
  agentIds: string[]
  /** Only the latest messages. `hasOlder` says whether there are more before them. */
  messages: Message[]
  hasOlder: boolean
  activities: Activity[]
  changes?: Changes
  attachments?: Attachment[]
}

/** The messages right before the ones the screen has. */
export type Older = { messages: Message[]; hasOlder: boolean }

export type Link = { state: 'online' } | { state: 'offline'; retryAt: number }

/** What changes inside one conversation. */
export type ConversationEvent =
  | { type: 'conversation'; conversation: Conversation }
  | { type: 'team'; conversationId: string; agentIds: string[] }
  | { type: 'message'; conversationId: string; message: Message }
  | { type: 'text'; conversationId: string; messageId: string; text: string }
  | { type: 'step'; conversationId: string; messageId: string; step: Step }
  | { type: 'approval'; conversationId: string; messageId: string; approval: Approval }
  | { type: 'answered'; conversationId: string; messageId: string; answer: Answer }
  | { type: 'closed'; conversationId: string; messageId: string }
  /** The whole list: it replaces the one before. */
  | { type: 'activities'; conversationId: string; activities: Activity[] }
  | { type: 'changes'; conversationId: string; changes?: Changes }
  | { type: 'attachments'; conversationId: string; attachments: Attachment[] }

type WorkspaceEvent = { type: 'workspace'; workspace: Workspace }

export type ServerEvent =
  | { type: 'link'; link: Link }
  | { type: 'upload'; conversationId: string; upload: Upload }
  | WorkspaceEvent
  | ConversationEvent

/** A frame from the server. `seq` grows by one numbering for the whole run of the server. */
export type ServerFrame =
  | { type: 'welcome'; run: string }
  | ({ type: 'reply'; request: number; error?: string } & Partial<ReplyData>)
  | WorkspaceEvent
  | (ConversationEvent & { seq: number })

type NewMessage = Pick<Message, 'id' | 'text'>

/** A command whose answer, or whose refusal, the screen waits for, because the person can do something about it. */
export type Question =
  | { type: 'older'; conversationId: string; before: string }
  | { type: 'folders'; path: string }
  | { type: 'addProject'; path: string }
  /** Changes the project of this tab. */
  | { type: 'project'; projectId: string }
  | { type: 'profile'; agentId: string }
  | { type: 'createAgent'; agentId: string; profile: Profile }
  | { type: 'updateAgent'; agentId: string; profile: Profile }
  | { type: 'removeAgent'; agentId: string }
  | { type: 'wholeFile'; conversationId: string; path: string }

/** A command the screen does not wait for: what happened comes back as events. */
export type Order =
  | { type: 'open'; conversationId: string }
  | { type: 'create'; conversationId: string; agentIds: string[]; message: NewMessage }
  | { type: 'send'; conversationId: string; message: NewMessage }
  | { type: 'stop' | 'resume'; conversationId: string; agentId: string }
  | { type: 'removeAttachment'; conversationId: string; id: string }

export type Command = Order | Question

type ReplyData = { older: Older; folders: Folders; projectId: string; profile: Profile; lines: DiffLine[] }

/** Where in its `reply` the answer to a question comes. The questions not listed here are only done or refused. */
export const ANSWERED_IN = {
  older: 'older',
  folders: 'folders',
  addProject: 'projectId',
  profile: 'profile',
  wholeFile: 'lines',
} as const

export type ReplyTo<T extends Question['type']> = T extends keyof typeof ANSWERED_IN ? ReplyData[(typeof ANSWERED_IN)[T]] : undefined

/** A frame from the tab. The server answers each command with a `reply` of the same `request`. */
export type TabFrame =
  /** `seq` is the last event seen of each conversation, counted in that `run` of the server. */
  | { type: 'start'; run?: string; projectId?: string; open: { id: string; seq?: number }[] }
  | (Command & { request: number })

/** The way to the server. */
export interface Connection {
  start(onEvent: (event: ServerEvent) => void): void
  /** Rejects with the reason the server gave. */
  ask<Q extends Question>(question: Q): Promise<ReplyTo<Q['type']>>
  open(conversationId: string): void
  /** The files go along: the agents find them when they answer. */
  create(conversationId: string, agentIds: string[], message: Message, files?: File[]): void
  send(conversationId: string, message: Message): void
  stop(conversationId: string, agentId: string): void
  resume(conversationId: string, agentId: string): void
  // Absent while the server cannot do it: the screen then does not offer it.
  answer?(conversationId: string, messageId: string, answer: Answer): void
  attach?(conversationId: string, files: File[]): void
  removeAttachment?(conversationId: string, id: string): void
  wholeFile?(conversationId: string, path: string): Promise<DiffLine[]>
}
