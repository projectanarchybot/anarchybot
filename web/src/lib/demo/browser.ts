/** A made-up shop seen through the browser of an agent, to show the screen without one. */
import type { BrowserCommand, BrowserEvents, BrowserLine, BrowserProfile, BrowserQuestion, BrowserState, BrowserTab, Taught, TaughtStep } from '../protocol'
import { replaced, without } from './settings'

const ORDERS = ['1041 · Ana', '1042 · Bruno', '1043 · Clara', '1044 · Davi']
const WATCHED = 2
const ROW = { left: 24, top: 120, step: 56, height: 44 }
const ADDRESS = 'https://loja-da-ana.exemplo/pedidos'
const TABS = [
  { id: 'pedidos', title: 'Pedidos', url: ADDRESS },
  { id: 'ajuda', title: 'Como enviar', url: 'https://loja-da-ana.exemplo/ajuda' },
]

/** What a person showed, as a showing under way lists it. */
const SHOWN: TaughtStep[] = [
  { do: 'open', url: 'https://luz.exemplo.com' },
  { do: 'click', target: { role: 'button', name: 'Entrar', url: 'https://luz.exemplo.com', near: '' }, signsIn: true, passing: false },
  { do: 'click', target: { role: 'link', name: 'Segunda via', url: 'https://luz.exemplo.com/conta', near: '' }, signsIn: false, passing: false },
]

/** The page as a site would draw it: its colours are its own, whatever the theme. */
function shop(width: number, height: number): HTMLCanvasElement {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const pen = canvas.getContext('2d')
  if (!pen) return canvas
  const box = (colour: string, x: number, y: number, wide: number, high: number) => {
    pen.fillStyle = colour
    pen.fillRect(x, y, wide, high)
  }
  const write = (text: string, x: number, y: number, size: number, colour = '#1c1f23') => {
    pen.fillStyle = colour
    pen.font = `${size}px sans-serif`
    pen.fillText(text, x, y)
  }
  box('#ffffff', 0, 0, width, height)
  box('#7a2e4f', 0, 0, width, 56)
  write('Loja da Ana', ROW.left, 36, 20, '#ffffff')
  write('Pedidos', ROW.left, 96, 24)
  ORDERS.forEach((order, index) => {
    const top = ROW.top + index * ROW.step
    box('#f2f3f5', ROW.left, top, width - 2 * ROW.left, ROW.height)
    write(order, ROW.left + 16, top + 28, 16)
  })
  return canvas
}

/** The profiles after what was asked of them. */
export function changedProfiles(profiles: BrowserProfile[], question: BrowserQuestion): BrowserProfile[] {
  switch (question.type) {
    case 'browserProfiles':
      return profiles
    case 'removeBrowserProfile':
      return without(profiles, question.id)
    case 'putBrowserProfile': {
      const { id, name, color, private: own, proxy, proxyUser, password, home, agentIds } = question
      const before = profiles.find((one) => one.id === id)
      const hasPassword = password !== undefined || (before?.hasPassword === true && before.proxy === proxy)
      return replaced(profiles, { id, name, color, owner: 'owner', private: own, proxy: proxy ?? null, proxyUser: proxyUser ?? null, hasPassword, home, agentIds })
    }
  }
}

export class DemoBrowser {
  /** The computer of the account it goes out by, while that does not answer. */
  constructor(private readonly homeGone?: string) {}

  #held = false
  #tabs = TABS
  #shown = TABS[0]!.id
  #whole = false
  #replaying: string | undefined
  #taught: Taught[] = [{ id: 'conta', name: 'Baixar a conta de luz', steps: SHOWN }]

  line(events: BrowserEvents, agentId: string): BrowserLine {
    let size = { width: 880, height: 640 }
    // As the server does: the next picture goes only once the last is on the screen, or an older
    // one, decoded later, could be drawn over a newer one.
    let drawing = false
    let stale = false
    const picture = () => {
      if (drawing) return void (stale = true)
      drawing = true
      stale = false
      const shown = () => {
        drawing = false
        if (stale) picture()
      }
      shop(size.width, size.height).toBlob((jpeg) => jpeg && events.picture(jpeg, shown), 'image/jpeg')
    }
    const show = () => {
      events.told(this.#state(size, agentId))
      picture()
    }
    const learned = () => events.told({ type: 'learned', agentId, learned: this.#taught })
    // After the screen is ready to take it, as a socket would be.
    const timer = setTimeout(() => {
      events.connected(true)
      show()
      learned()
    })
    return {
      send: (command: BrowserCommand) => {
        switch (command.type) {
          case 'size':
            size = { width: command.width, height: command.height }
            break
          case 'take':
          case 'give':
            this.#held = command.type === 'take'
            break
          case 'read':
            return events.told({ type: 'text', text: ['Loja da Ana', 'Pedidos', ...ORDERS].join('\n') })
          case 'go':
            return events.told({ type: 'notAddress' })
          case 'copy':
            return events.told({ type: 'copied', text: ORDERS[WATCHED]! })
          case 'newTab':
            this.#shown = `nova-${this.#tabs.length}`
            this.#tabs = [...this.#tabs, { id: this.#shown, title: '', url: 'about:blank' }]
            break
          case 'switchTab':
            this.#shown = command.id
            break
          case 'closeTab':
            this.#tabs = this.#tabs.filter((tab) => tab.id !== command.id)
            if (this.#shown === command.id) this.#shown = this.#tabs[0]!.id
            break
          case 'whole':
            this.#whole = command.on
            break
          case 'teach':
            this.#held = true
            show()
            return events.told({ type: 'teaching', steps: SHOWN })
          case 'taught':
            if (!command.name) return events.told({ type: 'teaching', steps: null })
            this.#taught = [...this.#taught, { id: command.name, name: command.name, steps: SHOWN }]
            return learned()
          case 'repeat':
            this.#replaying = this.#taught.find((one) => one.id === command.id)?.name
            break
          case 'stopRepeat':
            this.#replaying = undefined
            break
          case 'forget':
            this.#taught = this.#taught.filter((one) => one.id !== command.id)
            return learned()
          default:
            return
        }
        show()
      },
      close: () => clearTimeout(timer),
    }
  }

  #state({ width, height }: { width: number; height: number }, agentId: string): BrowserState {
    const row = { x: ROW.left, y: ROW.top + WATCHED * ROW.step, width: width - 2 * ROW.left, height: ROW.height }
    return {
      type: 'state',
      homeGone: this.homeGone,
      agentId,
      url: this.#tabs.find((tab) => tab.id === this.#shown)!.url,
      title: this.#tabs.find((tab) => tab.id === this.#shown)!.title,
      canBack: true,
      canForward: false,
      loading: false,
      held: this.#held,
      open: true,
      width,
      height,
      mark: this.#held ? null : row,
      tabs: this.#tabs.map((tab): BrowserTab => ({ ...tab, shown: tab.id === this.#shown })),
      whole: this.#whole,
      replay: this.#replaying ? { name: this.#replaying, step: 3, total: 4, waiting: null } : null,
      log: [
        { deed: 'open', on: 'a loja', ok: true, afterMs: 4_000 },
        { deed: 'click', on: 'Entrar', ok: true, afterMs: 21_000 },
        { deed: 'click', on: 'Pedidos', ok: true, afterMs: 38_000 },
        { deed: 'look', on: 'o pedido 1043', ok: null, afterMs: 72_000 },
      ],
    }
  }
}
