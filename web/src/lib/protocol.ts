/** What the server and the screen say to each other. The Rust side follows the same contract: change both together. */

export type AgentShape = 'domes' | 'pinwheel' | 'leaf' | 'ring'
export type AgentColor = 'orange' | 'blue' | 'green' | 'violet'

export type Agent = {
  id: string
  name: string
  role: string
  engine: 'claude' | 'codex'
  shape: AgentShape
  color: AgentColor
  /** Still signs its old messages, but can no longer be chosen or called. */
  removed?: true
}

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
  project: { name: string; path: string }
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

export type FileChange = { path: string; added: number; removed: number; lines: DiffLine[] }

export type Changes = {
  agentId: string
  branch: string
  files: FileChange[]
  testsPassed?: number
  reviews: { agentId: string; text: string }[]
  /** The message holding the request to send these changes, while it waits. */
  approvalMessageId?: string
}

export type Attachment = { id: string; name: string; bytes: number; kind: 'image' | 'text' }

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

export type ServerEvent = { type: 'link'; link: Link } | WorkspaceEvent | ConversationEvent

/** A frame from the server. `seq` grows by one numbering for the whole run of the server. */
export type ServerFrame =
  | { type: 'welcome'; run: string }
  | { type: 'reply'; request: number; error?: string; older?: Older }
  | WorkspaceEvent
  | (ConversationEvent & { seq: number })

type NewMessage = Pick<Message, 'id' | 'text'>

export type Command =
  | { type: 'open'; conversationId: string }
  | { type: 'older'; conversationId: string; before: string }
  | { type: 'create'; conversationId: string; agentIds: string[]; message: NewMessage }
  | { type: 'send'; conversationId: string; message: NewMessage }
  | { type: 'stop' | 'resume'; conversationId: string; agentId: string }

/** A frame from the tab. The server answers each command with a `reply` of the same `request`. */
export type TabFrame =
  /** `seq` is the last event seen of each conversation, counted in that `run` of the server. */
  | { type: 'start'; run?: string; open: { id: string; seq?: number }[] }
  | (Command & { request: number })

/** The way to the server. The screen never waits on a command: what happened comes back as events. */
export interface Connection {
  start(onEvent: (event: ServerEvent) => void): void
  open(conversationId: string): void
  older(conversationId: string, beforeMessageId: string): Promise<Older>
  create(conversationId: string, agentIds: string[], message: Message): void
  send(conversationId: string, message: Message): void
  stop(conversationId: string, agentId: string): void
  resume(conversationId: string, agentId: string): void
  // Absent while the server cannot do it: the screen then does not offer it.
  answer?(conversationId: string, messageId: string, answer: Answer): void
  attach?(conversationId: string, files: File[]): void
  wholeFile?(conversationId: string, path: string): Promise<DiffLine[]>
}
