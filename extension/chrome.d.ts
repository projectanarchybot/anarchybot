/** What the extension uses of the browser, and nothing else of it. */
declare namespace chrome {
  type Event<Listener> = { addListener(listener: Listener): void; removeListener(listener: Listener): void }

  namespace action {
    const onClicked: Event<(tab: tabs.Tab) => void>
  }

  namespace sidePanel {
    function open(where: { windowId: number }): Promise<void>
  }

  namespace runtime {
    const id: string
    type Sender = { id?: string; tab?: tabs.Tab }
    const onMessage: Event<(message: unknown, sender: Sender, respond: (answer: unknown) => void) => boolean | void>
    function sendMessage(message: unknown): Promise<unknown>
    function openOptionsPage(): Promise<void>
    function getManifest(): { homepage_url?: string }
  }

  namespace storage {
    const local: {
      get(keys: string[]): Promise<Record<string, unknown>>
      set(items: Record<string, unknown>): Promise<void>
      remove(keys: string[]): Promise<void>
      setAccessLevel(access: { accessLevel: 'TRUSTED_CONTEXTS' }): Promise<void>
    }
    const onChanged: Event<() => void>
  }

  namespace tabs {
    /** `url` and `title` are said only of a tab the person gave, or of a site they chose. */
    type Tab = { id?: number; windowId: number; active: boolean; incognito: boolean; status?: 'loading' | 'complete'; url?: string; title?: string }
    function query(filter: { active: boolean; currentWindow: boolean }): Promise<Tab[]>
    function get(id: number): Promise<Tab>
    function create(tab: { url: string }): Promise<Tab>
    function sendMessage(id: number, message: unknown): Promise<unknown>
    function captureVisibleTab(windowId: number, options: { format: 'jpeg'; quality: number }): Promise<string>
    const onUpdated: Event<(id: number, change: { status?: 'loading' | 'complete'; url?: string }, tab: Tab) => void>
    const onActivated: Event<(active: { tabId: number; windowId: number }) => void>
    const onRemoved: Event<(id: number) => void>
  }

  namespace scripting {
    /** What `func` gives back, awaited by the browser. It is sent as written, with `args`. */
    function executeScript<Result, Args extends unknown[] = []>(injection: {
      target: { tabId: number }
      files?: string[]
      func?: (...args: Args) => Result
      args?: Args
    }): Promise<{ result?: Awaited<Result> }[]>
  }

  namespace permissions {
    function request(wanted: { origins: string[] }): Promise<boolean>
    function contains(wanted: { origins: string[] }): Promise<boolean>
    function remove(unwanted: { origins: string[] }): Promise<boolean>
  }
}

/** A script of the server that is one function, taken as it is written. */
declare module '*?function' {
  const run: (spec: object, ...held: Element[]) => unknown
  export default run
}
