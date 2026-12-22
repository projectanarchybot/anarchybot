/** A made-up shop seen through the browser of an agent, to show the screen without one. */
import type { BrowserCommand, BrowserEvents, BrowserLine, BrowserState } from '../protocol'

const ORDERS = ['1041 · Ana', '1042 · Bruno', '1043 · Clara', '1044 · Davi']
const WATCHED = 2
const ROW = { left: 24, top: 120, step: 56, height: 44 }
const ADDRESS = 'https://loja-da-ana.exemplo/pedidos'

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

export class DemoBrowser {
  #held = false

  line(events: BrowserEvents): BrowserLine {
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
      events.told(this.#state(size))
      picture()
    }
    // After the screen is ready to take it, as a socket would be.
    const timer = setTimeout(() => {
      events.connected(true)
      show()
    })
    return {
      send: (command: BrowserCommand) => {
        if (command.type === 'size') size = { width: command.width, height: command.height }
        else if (command.type === 'take' || command.type === 'give') this.#held = command.type === 'take'
        else if (command.type === 'read') return events.told({ type: 'text', text: ['Loja da Ana', 'Pedidos', ...ORDERS].join('\n') })
        else if (command.type === 'go') return events.told({ type: 'notAddress' })
        else return
        show()
      },
      close: () => clearTimeout(timer),
    }
  }

  #state({ width, height }: { width: number; height: number }): BrowserState {
    const row = { x: ROW.left, y: ROW.top + WATCHED * ROW.step, width: width - 2 * ROW.left, height: ROW.height }
    return {
      type: 'state',
      agentId: 'nina',
      url: ADDRESS,
      title: 'Pedidos',
      canBack: true,
      canForward: false,
      loading: false,
      held: this.#held,
      open: true,
      width,
      height,
      mark: this.#held ? null : row,
      log: [
        { deed: 'open', on: 'a loja', ok: true, afterMs: 4_000 },
        { deed: 'click', on: 'Entrar', ok: true, afterMs: 21_000 },
        { deed: 'click', on: 'Pedidos', ok: true, afterMs: 38_000 },
        { deed: 'look', on: 'o pedido 1043', ok: null, afterMs: 72_000 },
      ],
    }
  }
}
