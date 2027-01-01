import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { CONTRACT, LEAST_CONTRACT, type Message, type Reason, type ServerEvent, type ServerFrame, type TabFrame } from './protocol'
import { LiveServer, liveAddress } from './server'

class FakeSocket {
  static readonly OPEN = 1
  static made: FakeSocket[] = []
  readyState = 0
  sent: TabFrame[] = []
  onopen: (() => void) | undefined
  onmessage: ((event: { data: string }) => void) | undefined
  onclose: ((event: { code: number }) => void) | undefined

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

  drop(code = 1006): void {
    this.readyState = 3
    this.onclose?.({ code })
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

/** What `GET /session` answers; 0 is a server that cannot be reached. */
let session: number

/** The connection falls, and whatever the server is asked about it has been answered. */
async function drop(code?: number): Promise<void> {
  socket().drop(code)
  await vi.advanceTimersByTimeAsync(0)
}

/** How long until the next attempt after the connection falls now. */
async function fall(): Promise<number> {
  await drop()
  const last = events.at(-1)
  if (last?.type !== 'link' || last.link.state !== 'offline') throw new Error('no offline notice')
  return last.link.retryAt - Date.now()
}

/** A browser that keeps what it is given, emptied before each test. */
function keptByTheBrowser(): Map<string, string> {
  const kept = new Map<string, string>()
  beforeEach(() => {
    kept.clear()
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => kept.get(key) ?? null,
      setItem: (key: string, value: string) => kept.set(key, value),
    })
  })
  return kept
}

beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(Math, 'random').mockReturnValue(0)
  events = []
  FakeSocket.made = []
  browser = new EventTarget()
  tab = Object.assign(new EventTarget(), { visibilityState: 'visible' })
  session = 204
  vi.stubGlobal('WebSocket', FakeSocket)
  vi.stubGlobal('fetch', async () => {
    if (session === 0) throw new TypeError('unreachable')
    return { status: session }
  })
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

/** What every `start` says besides what the tab shows: its time zone and the contract it speaks. */
const greeting = { zone: expect.any(String) as unknown, contract: CONTRACT, least: LEAST_CONTRACT, parts: true }
const greetedThenOpened = [
  { type: 'start', ...greeting, open: [] },
  { type: 'open', request: 1, conversationId: 'c1' },
]

describe('every connection', () => {
  it('begins with start, then the commands given before it was open', () => {
    const server = started()
    server.open('c1')
    socket().accept()
    expect(socket().sent).toEqual(greetedThenOpened)
  })

  it('tells what is shown and the last thing seen of each one', async () => {
    const server = started()
    socket().accept()
    socket().receive({ seq: 4, type: 'conversation', conversation: { id: 'c1', title: '', agentIds: [], messages: [], hasOlder: false, activities: [] } })
    socket().receive(team(7))
    server.create('c2', ['nina'], message)
    await fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'a', ...greeting, open: [{ id: 'c1', seq: 7 }, { id: 'c2' }] })
  })

  it('forgets how far it was when the server is another run', async () => {
    started()
    socket().accept('a')
    socket().receive(team(7))
    await fall()
    vi.advanceTimersByTime(300)
    socket().accept('b')
    await fall()
    vi.advanceTimersByTime(600)
    socket().accept('b')
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'b', ...greeting, open: [{ id: 'c1' }] })
  })

  it('sends again, in order, only what had no reply', async () => {
    const server = started()
    server.typing('c1', 'o')
    socket().accept()
    server.typing('c1', 'oi')
    server.send('c1', message)
    server.stop('c1', 'nina')
    server.resume('c1', 'nina')
    socket().receive({ type: 'reply', request: 4 })
    await fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent.slice(1)).toEqual([
      { type: 'send', request: 3, conversationId: 'c1', message: { id: 'm1', text: 'oi' } },
      { type: 'resume', request: 5, conversationId: 'c1', agentId: 'nina' },
    ])
  })
})

describe('waiting to try again', () => {
  it('waits longer each time, up to a ceiling', async () => {
    started()
    const waits: number[] = []
    for (let attempt = 0; attempt < 8; attempt++) {
      const wait = await fall()
      vi.advanceTimersByTime(wait)
      waits.push(wait)
    }
    expect(waits).toEqual([300, 600, 1200, 2400, 4800, 9600, 10_000, 10_000])
    expect(FakeSocket.made).toHaveLength(9)
  })

  it('leaves part of the wait to chance', async () => {
    vi.spyOn(Math, 'random').mockReturnValue(0.5)
    started()
    expect(await fall()).toBe(255)
  })

  it('starts over only after a connection that lasted', async () => {
    started()
    socket().accept()
    expect(await fall()).toBe(300)
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(await fall()).toBe(600)
    vi.advanceTimersByTime(600)
    socket().accept()
    vi.advanceTimersByTime(5000)
    expect(await fall()).toBe(300)
  })

  it.each([
    ['the network is back', () => browser.dispatchEvent(new Event('online'))],
    ['the tab is looked at', () => tab.dispatchEvent(new Event('visibilitychange'))],
  ])('tries at once when %s', async (_, happen) => {
    started()
    happen()
    expect(FakeSocket.made).toHaveLength(1)
    await fall()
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
  /** A connected server refuses the message just sent. */
  function refuseSend(reason?: Reason) {
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    server.send('c1', message)
    socket().receive({ type: 'reply', request: 1, error: 'no', reason })
    return warn
  }

  it('answers older messages after the connection came back', async () => {
    const server = started()
    socket().accept()
    const older = olderThan(server)
    await fall()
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
    await expect(older).rejects.toMatchObject({ reason: 'server' })
  })

  it('gives back the reason of the refusal', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    const added = server.ask({ type: 'addProject', path: '~/x' })
    socket().receive({ type: 'reply', request: 1, error: 'no such folder', reason: 'folder' })
    await expect(added).rejects.toMatchObject({ reason: 'folder' })
  })

  it('gives back a message that was not taken', () => {
    refuseSend('missing')
    expect(events.at(-1)).toEqual({
      type: 'refused',
      command: 'send',
      conversationId: 'c1',
      message: { id: 'm1', text: 'oi' },
      reason: 'missing',
    })
  })

  it('asks how the conversation really is when a command is refused', () => {
    const warn = refuseSend()
    expect(socket().sent.at(-1)).toEqual({ type: 'open', request: 2, conversationId: 'c1' })
    socket().receive({ type: 'reply', request: 2, error: 'gone' })
    expect(socket().sent).toHaveLength(3)
    expect(warn).toHaveBeenCalledTimes(2)
  })

  it('stops showing to the server a conversation that could not be created', async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {})
    const server = started()
    socket().accept()
    server.create('c1', ['nina'], message)
    socket().receive({ type: 'reply', request: 1, error: 'no' })
    await fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent).toEqual([{ type: 'start', run: 'a', ...greeting, open: [] }])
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
  const kept = keptByTheBrowser()

  const workspace = (id: string): ServerFrame => ({
    type: 'workspace',
    workspace: { project: { id, name: id, path: `~/${id}` }, projects: [], models: { claude: [], codex: [] }, agents: [], conversations: [], requests: [], live: [] },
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
    expect(socket().sent[0]).toEqual({ type: 'start', projectId: 'loja', ...greeting, open: [] })
  })

  it('stays the one on screen after the connection falls, without being a choice', async () => {
    started()
    socket().accept()
    socket().receive(workspace('site'))
    await fall()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'a', projectId: 'site', ...greeting, open: [] })
    expect(kept.has('project')).toBe(false)
  })
})

describe('a session that is not there', () => {
  keptByTheBrowser()

  const last = () => events.at(-1)

  it('waits to be let in on a first visit, and stops trying', async () => {
    session = 401
    started()
    await drop()
    expect(events).toEqual([{ type: 'link', link: { state: 'signedOut', expired: false } }])
    vi.advanceTimersByTime(60_000)
    expect(FakeSocket.made).toHaveLength(1)
  })

  it('says it expired when this browser was in, after the server ends it', async () => {
    started()
    socket().accept()
    session = 401
    await drop(1008)
    expect(last()).toEqual({ type: 'link', link: { state: 'signedOut', expired: true } })
  })

  it.each([
    ['account', { door: 'account', arrival: 'waiting', computer: 'Casa', site: 'https://exemplo.com/' }],
    ['server', { door: 'home', joined: false, here: true }],
  ])('says how the door of the %s stands', async (_, door) => {
    vi.stubGlobal('fetch', async () => ({ status: 401, json: async () => door }))
    started()
    await drop()
    expect(last()).toEqual({ type: 'link', link: { state: 'signedOut', expired: false, door } })
  })

  it('goes on trying after a refused connection when the server says it may come in', async () => {
    started()
    await drop()
    expect(last()).toMatchObject({ type: 'link', link: { state: 'offline' } })
  })

  it('goes on trying while the server cannot be reached', async () => {
    session = 0
    started()
    await drop()
    expect(last()).toMatchObject({ type: 'link', link: { state: 'offline' } })
  })

  it('connects again once the person entered, with what was waiting', async () => {
    session = 401
    const server = started()
    server.open('c1')
    await drop()
    server.reconnect()
    socket().accept()
    expect(socket().sent).toEqual(greetedThenOpened)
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

  it('hold back what was said until they are there, in order, even across a lost connection', async () => {
    const server = started()
    socket().accept()
    server.create('c1', ['nina'], message, [file('a b.txt'), file('c')])
    server.send('c1', { id: 'm2', at: 2, text: 'e isto' })
    server.send('c2', { id: 'm3', at: 3, text: 'outra' })
    const types = () => socket().sent.map((frame) => frame.type)
    expect(types()).toEqual(['start', 'send'])
    expect(FakeRequest.made[0]!.url).toBe('/files?conversation=c1&name=a+b.txt')

    await fall()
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

describe('a message waiting for a file when the page is loaded again', () => {
  const stores = new Map<string, Map<string, Response>>()
  const locks = new Set<string>()
  const store = (name: string) => {
    const kept = stores.get(name) ?? new Map<string, Response>()
    stores.set(name, kept)
    return {
      put: async (key: string, value: Response) => void kept.set(key, value),
      delete: async (key: string) => kept.delete(key),
      keys: async () => [...kept.keys()].map((key) => ({ url: `http://here${key}` })),
      match: async (request: { url: string }) => kept.get(new URL(request.url).pathname)?.clone(),
    }
  }

  beforeEach(() => {
    stores.clear()
    locks.clear()
    FakeRequest.made = []
    vi.stubGlobal('XMLHttpRequest', FakeRequest)
    const caches = { open: async (name: string) => store(name), has: async (name: string) => stores.has(name) }
    vi.stubGlobal('caches', caches)
    vi.stubGlobal('window', Object.assign(browser, { caches }))
    vi.stubGlobal('navigator', {
      locks: {
        request: (name: string, hold: () => Promise<void>) => {
          locks.add(name)
          return hold().then(() => void locks.delete(name))
        },
        query: async () => ({ held: [...locks].map((name) => ({ name })) }),
      },
    })
  })

  const entered = (id: string): LiveServer => {
    const server = started()
    socket().accept()
    socket().receive({ type: 'welcome', run: 'a', me: { id } } as unknown as ServerFrame)
    socket().receive({ type: 'workspace', workspace: {} } as unknown as ServerFrame)
    return server
  }
  const sent = () => socket().sent.filter((frame) => frame.type === 'send')
  const waitingKept = () => stores.get('waiting')?.size ?? 0

  /** Ana says something while a file is on its way, and it is written down. */
  async function saidWithAFile(): Promise<void> {
    const server = entered('ana')
    server.attach('c1', [new File(['abc'], 'a.txt')])
    server.send('c1', message)
    await vi.waitFor(() => expect(waitingKept()).toBe(1))
  }

  it('goes after the file, which is sent again', async () => {
    await saidWithAFile()
    expect(sent()).toEqual([])

    // The page goes, and what it held with it.
    locks.clear()
    FakeRequest.made = []
    entered('ana')
    await vi.waitFor(() => expect(FakeRequest.made).toHaveLength(1))
    expect(FakeRequest.made[0]!.url).toBe('/files?conversation=c1&name=a.txt')
    expect(sent()).toEqual([])
    FakeRequest.made[0]!.end(201)
    expect(sent()).toMatchObject([{ conversationId: 'c1', message: { id: 'm1' } }])
    await vi.waitFor(() => expect(waitingKept()).toBe(0))
  })

  it('is left alone while its tab is open, and by another person', async () => {
    await saidWithAFile()

    FakeRequest.made = []
    entered('ana')
    await vi.advanceTimersByTimeAsync(100)
    locks.clear()
    entered('bia')
    await vi.advanceTimersByTimeAsync(100)
    expect(FakeRequest.made).toHaveLength(0)
    expect(waitingKept()).toBe(1)
  })
})

describe('a server of another version', () => {
  const linked = () => events.flatMap((event) => (event.type === 'link' ? [event.link] : []))

  it.each([
    ['of this version', { version: __VERSION__, contract: CONTRACT }, undefined],
    ['that says nothing of itself', {}, undefined],
    ['of another version', { version: '99.0.0', contract: CONTRACT }, '99.0.0'],
    ['too old for this page', { contract: LEAST_CONTRACT - 1 }, ''],
  ])('%s', (_, said, renew) => {
    started()
    socket().accept()
    socket().receive({ type: 'welcome', run: 'b', ...said })
    expect(linked().at(-1)).toEqual({ state: 'online', ...(renew !== undefined && { renew }) })
  })

  it('may send what this page does not know of, which is left alone', async () => {
    started()
    socket().accept()
    socket().receive({ type: 'somethingNew', seq: 1 } as unknown as ServerFrame)
    await drop()
    vi.advanceTimersByTime(300)
    socket().accept()
    expect(socket().sent[0]).toEqual({ type: 'start', run: 'a', ...greeting, open: [] })
  })

  it('is not left behind while something asked of it has no answer', () => {
    const server = started()
    socket().accept()
    expect(server.settled()).toBe(true)
    server.open('c1')
    expect(server.settled()).toBe(false)
    socket().receive({ type: 'reply', request: 1 })
    expect(server.settled()).toBe(true)
  })
})
