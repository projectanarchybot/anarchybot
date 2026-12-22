import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { Message, ServerEvent, ServerFrame, TabFrame } from './protocol'
import { LiveServer, liveAddress } from './server'

class FakeSocket {
  static readonly OPEN = 1
  static made: FakeSocket[] = []
  readyState = 0
  sent: TabFrame[] = []
  onopen: (() => void) | undefined
  onmessage: ((event: { data: string }) => void) | undefined
  onclose: (() => void) | undefined

  constructor() {
    FakeSocket.made.push(this)
  }

  send(data: string): void {
    this.sent.push(JSON.parse(data) as TabFrame)
  }

  accept(run = 'a'): void {
    this.readyState = FakeSocket.OPEN
    this.onopen?.()
    this.receive({ type: 'welcome', run })
  }

  receive(frame: ServerFrame): void {
    this.onmessage?.({ data: JSON.stringify(frame) })
  }

  drop(): void {
    this.readyState = 3
    this.onclose?.()
  }
}

const socket = (): FakeSocket => FakeSocket.made.at(-1)!
const olderThan = (server: LiveServer) => server.ask({ type: 'older', conversationId: 'c1', before: 'm1' })
const message: Message = { id: 'm1', at: 1, text: 'oi' }
const team = (seq: number): ServerFrame => ({ seq, type: 'team', conversationId: 'c1', agentIds: ['nina'] })

let events: ServerEvent[]
let browser: EventTarget
let tab: EventTarget & { visibilityState: string }

function started(): LiveServer {
  const server = new LiveServer('ws://here/live')
  server.start((event) => events.push(event))
  return server
}

/** How long until the next attempt after the connection falls now. */
function fall(): number {
  socket().drop()
  const last = events.at(-1)
  if (last?.type !== 'link' || last.link.state !== 'offline') throw new Error('no offline notice')
  return last.link.retryAt - Date.now()
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(Math, 'random').mockReturnValue(0)
  events = []
  FakeSocket.made = []
  browser = new EventTarget()
  tab = Object.assign(new EventTarget(), { visibilityState: 'visible' })
  vi.stubGlobal('WebSocket', FakeSocket)
  vi.stubGlobal('window', browser)
  vi.stubGlobal('document', tab)
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it('follows the page in being secure or not', () => {
  expect(liveAddress({ protocol: 'http:', host: 'here:80' })).toBe('ws://here:80/live')
  expect(liveAddress({ protocol: 'https:', host: 'there' })).toBe('wss://there/live')
})

describe('every connection', () => {
  it('begins with start, then the commands given before it was open', () => {
    const server = started()
    server.open('c1')
    socket().accept()
    expect(socket().sent).toEqual([
      { type: 'start', open: [] },
      { type: 'open', request: 1, conversationId: 'c1' },
    ])
  })

  it('tells what is shown and the last thing seen of each one', () => {
    const server = started()
    socket().accept()
    socket().receive({ seq: 4, type: 'conversation', conversation: { id: 'c1', title: '', agentIds: [], messages: [], hasOlder: false, activities: [] } })
    socket().receive(team(7))
    server.create('c2', ['nina'], message)
    fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'a', open: [{ id: 'c1', seq: 7 }, { id: 'c2' }] })
  })

  it('forgets how far it was when the server is another run', () => {
    started()
    socket().accept('a')
    socket().receive(team(7))
    fall()
    vi.advanceTimersByTime(300)
    socket().accept('b')
    fall()
    vi.advanceTimersByTime(600)
    socket().accept('b')
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'b', open: [{ id: 'c1' }] })
  })

  it('sends again, in order, only what had no reply', () => {
    const server = started()
    socket().accept()
    server.send('c1', message)
    server.stop('c1', 'nina')
    server.resume('c1', 'nina')
    socket().receive({ type: 'reply', request: 2 })
    fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent.slice(1)).toEqual([
      { type: 'send', request: 1, conversationId: 'c1', message: { id: 'm1', text: 'oi' } },
      { type: 'resume', request: 3, conversationId: 'c1', agentId: 'nina' },
    ])
  })
})

describe('waiting to try again', () => {
  it('waits longer each time, up to a ceiling', () => {
    started()
    const waits = Array.from({ length: 8 }, () => {
      const wait = fall()
      vi.advanceTimersByTime(wait)
      return wait
    })
    expect(waits).toEqual([300, 600, 1200, 2400, 4800, 9600, 10_000, 10_000])
    expect(FakeSocket.made).toHaveLength(9)
  })

  it('leaves part of the wait to chance', () => {
    vi.spyOn(Math, 'random').mockReturnValue(0.5)
    started()
    expect(fall()).toBe(255)
  })

  it('starts over only after a connection that lasted', () => {
    started()
    socket().accept()
    expect(fall()).toBe(300)
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(fall()).toBe(600)
    vi.advanceTimersByTime(600)
    socket().accept()
    vi.advanceTimersByTime(5000)
    expect(fall()).toBe(300)
  })

  it.each([
    ['the network is back', () => browser.dispatchEvent(new Event('online'))],
    ['the tab is looked at', () => tab.dispatchEvent(new Event('visibilitychange'))],
  ])('tries at once when %s', (_, happen) => {
    started()
    happen()
    expect(FakeSocket.made).toHaveLength(1)
    fall()
    happen()
    expect(FakeSocket.made).toHaveLength(2)
    vi.advanceTimersByTime(10_000)
    expect(FakeSocket.made).toHaveLength(2)
  })

  it('says when the connection is back', () => {
    started()
    socket().accept()
    expect(events).toEqual([{ type: 'link', link: { state: 'online' } }])
  })
})

describe('replies', () => {
  it('answers older messages after the connection came back', async () => {
    const server = started()
    socket().accept()
    const older = olderThan(server)
    fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent.at(-1)).toEqual({ type: 'older', request: 1, conversationId: 'c1', before: 'm1' })
    socket().receive({ type: 'reply', request: 1, older: { messages: [message], hasOlder: false } })
    await expect(older).resolves.toEqual({ messages: [message], hasOlder: false })
  })

  it('gives up on older messages that were refused', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    const older = olderThan(server)
    socket().receive({ type: 'reply', request: 1, error: 'no' })
    await expect(older).rejects.toThrow('no')
  })

  it('asks how the conversation really is when a command is refused', () => {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    server.send('c1', message)
    socket().receive({ type: 'reply', request: 1, error: 'no' })
    expect(socket().sent.at(-1)).toEqual({ type: 'open', request: 2, conversationId: 'c1' })
    socket().receive({ type: 'reply', request: 2, error: 'gone' })
    expect(socket().sent).toHaveLength(3)
    expect(warn).toHaveBeenCalledTimes(2)
  })

  it('stops showing to the server a conversation that could not be created', () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    server.create('c1', ['nina'], message)
    socket().receive({ type: 'reply', request: 1, error: 'no' })
    fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent).toEqual([{ type: 'start', run: 'a', open: [] }])
  })
})

describe('questions', () => {
  it('give back what the reply carries, and nothing for what is only done', async () => {
    const server = started()
    socket().accept()
    const added = server.ask({ type: 'addProject', path: '~/loja' })
    const removed = server.ask({ type: 'removeAgent', agentId: 'nina' })
    socket().receive({ type: 'reply', request: 1, projectId: 'loja' })
    socket().receive({ type: 'reply', request: 2 })
    await expect(added).resolves.toBe('loja')
    await expect(removed).resolves.toBeUndefined()
  })

  it('give up on a reply without what was asked for', async () => {
    const server = started()
    socket().accept()
    const profile = server.ask({ type: 'profile', agentId: 'nina' })
    socket().receive({ type: 'reply', request: 1 })
    await expect(profile).rejects.toThrow('profile')
  })
})

describe('the project of the tab', () => {
  let kept: Map<string, string>

  beforeEach(() => {
    kept = new Map()
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
    })
  })

  const workspace = (id: string): ServerFrame => ({
    type: 'workspace',
    workspace: { project: { id, name: id, path: `~/${id}` }, projects: [], models: { claude: [], codex: [] }, agents: [], conversations: [], live: [] },
  })

  it('is remembered once chosen, and asked for on the next visit', async () => {
    const server = started()
    socket().accept()
    const changed = server.ask({ type: 'project', projectId: 'loja' })
    socket().receive(workspace('loja'))
    socket().receive({ type: 'reply', request: 1 })
    await changed
    started()
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', projectId: 'loja', open: [] })
  })

  it('stays the one on screen after the connection falls, without being a choice', () => {
    started()
    socket().accept()
    socket().receive(workspace('site'))
    fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'a', projectId: 'site', open: [] })
    expect(kept.size).toBe(0)
  })
})

/** An upload that ends when the test says so. */
class FakeRequest {
  static made: FakeRequest[] = []
  status = 0
  url = ''
  upload: { onprogress?: (event: { loaded: number }) => void } = {}
  onloadend: (() => void) | undefined

  constructor() {
    FakeRequest.made.push(this)
  }

  open(_method: string, url: string): void {
    this.url = url
  }

  send(): void {}

  end(status: number): void {
    this.status = status
    this.onloadend?.()
  }
}

describe('attached files', () => {
  beforeEach(() => {
    FakeRequest.made = []
    vi.stubGlobal('XMLHttpRequest', FakeRequest)
  })

  const file = (name: string, size = 3) => ({ name, size }) as File
  const uploads = () => events.flatMap((event) => (event.type === 'upload' ? [event.upload] : []))

  it('hold back what was said until they are there, in order, even across a lost connection', () => {
    const server = started()
    socket().accept()
    server.create('c1', ['nina'], message, [file('a b.txt'), file('c')])
    server.send('c1', { id: 'm2', at: 2, text: 'e isto' })
    server.send('c2', { id: 'm3', at: 3, text: 'outra' })
    const types = () => socket().sent.map((frame) => frame.type)
    expect(types()).toEqual(['start', 'send'])
    expect(FakeRequest.made[0]!.url).toBe('/files?conversation=c1&name=a+b.txt')

    fall()
    FakeRequest.made[0]!.end(201)
    FakeRequest.made[1]!.end(507)
    vi.advanceTimersByTime(60_000)
    socket().accept()

    expect(types()).toEqual(['start', 'send', 'create', 'send'])
    expect(uploads().map((upload) => [upload.name, upload.done, upload.refusal])).toContainEqual(['c', undefined, 'noSpace'])
  })

  it('tells how far each one is, and refuses at once what is too big', () => {
    const server = started()
    socket().accept()
    server.attach('c1', [file('a', 10), file('big', 26 * 1024 * 1024)])
    FakeRequest.made[0]!.upload.onprogress?.({ loaded: 5 })
    FakeRequest.made[0]!.end(401)

    expect(FakeRequest.made).toHaveLength(1)
    expect(uploads().map((upload) => [upload.name, upload.sent, upload.refusal])).toEqual([
      ['a', 0, undefined],
      ['big', 0, 'tooBig'],
      ['a', 5, undefined],
      ['a', 0, 'noSession'],
    ])
  })
})
