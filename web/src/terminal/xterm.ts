import { FitAddon } from '@xterm/addon-fit'
import { WebLinksAddon } from '@xterm/addon-web-links'
import { Terminal, type ITheme } from '@xterm/xterm'
import '@xterm/xterm/css/xterm.css'
import { t } from '../lib/page-texts'
import type { TerminalEvents, TerminalLine } from '../lib/protocol'
import { takeStyles } from './styles'

type Hooks = {
  connect(events: TerminalEvents): Promise<TerminalLine>
  resized(cols: number, rows: number): void
  /** The keys that take the focus out: the terminal keeps every other one, Tab and Escape included. */
  leave(): void
  ended(): void
}

/** What is on screen for one terminal, until disposed of. The colours are those of the element it is in. */
export function showTerminal(host: HTMLElement, hooks: Hooks): { dispose(): void } {
  const giveStylesBack = takeStyles()
  Terminal.strings.promptLabel = t.terminal.input
  Terminal.strings.tooMuchOutput = t.terminal.tooMuch

  const terminal = new Terminal({
    fontFamily: getComputedStyle(host).fontFamily,
    fontSize: 13,
    lineHeight: 1.4,
    theme: themeOf(host),
    minimumContrastRatio: 4.5,
    screenReaderMode: true,
    // Addresses a program marks as links, opened only by a click, as the ones written out.
    linkHandler: { activate: (_, address) => open(address) },
  })
  const fit = new FitAddon()
  terminal.loadAddon(fit)
  terminal.loadAddon(new WebLinksAddon((_, address) => open(address)))
  terminal.attachCustomKeyEventHandler((event) => {
    if (!(event.ctrlKey && event.shiftKey && event.code === 'KeyX')) return true
    if (event.type === 'keydown') hooks.leave()
    return false
  })
  terminal.open(host)
  terminal.onResize(({ cols, rows }) => hooks.resized(cols, rows))

  // What was shown before is shown again, and the answers it draws from the terminal are not typed anew. What the
  // person types meanwhile waits: unlike those answers, it does not begin with an escape.
  let typing = false
  let early = ''
  const line = hooks.connect({
    output(bytes, replay, shown) {
      if (!replay) return terminal.write(bytes, shown)
      typing = false
      terminal.reset()
      terminal.write(bytes, () => {
        typing = true
        type(encoder.encode(early))
        early = ''
        hooks.resized(terminal.cols, terminal.rows)
      })
    },
    ended: hooks.ended,
  })
  const encoder = new TextEncoder()
  const type = (bytes: Uint8Array) => void line.then((one) => one.type(bytes))
  terminal.onData((typed) => {
    if (typing) type(encoder.encode(typed))
    else if (!typed.startsWith('\x1b')) early += typed
  })
  // Mouse reports are bytes, not text.
  terminal.onBinary((typed) => typing && type(Uint8Array.from(typed, (one) => one.charCodeAt(0))))

  const size = new ResizeObserver(() => fit.fit())
  size.observe(host)
  terminal.focus()

  return {
    dispose() {
      size.disconnect()
      void line.then((one) => one.close())
      terminal.dispose()
      giveStylesBack()
    },
  }
}

/** Programs name any address: only those of the web are opened, apart from this page. */
function open(address: string): void {
  if (/^https?:\/\//i.test(address)) window.open(address, '_blank', 'noopener,noreferrer')
}

function themeOf(host: HTMLElement): ITheme {
  const probe = host.appendChild(document.createElement('i'))
  // A change of colour that took any time would be read as the one before.
  probe.style.transition = 'none'
  const color = (name: string) => {
    probe.style.color = `var(--${name})`
    return getComputedStyle(probe).color
  }
  const [red, green, yellow, blue, magenta, cyan] = ['red-ink', 'green', 'orange-ink', 'blue-ink', 'violet-ink', 'green-ink'].map(color)
  const ink = color('ink')
  const theme: ITheme = {
    background: color('window'),
    foreground: ink,
    cursor: ink,
    selectionBackground: color('line'),
    black: color('field'),
    brightBlack: color('muted'),
    white: ink,
    brightWhite: ink,
    red,
    brightRed: red,
    green,
    brightGreen: green,
    yellow,
    brightYellow: yellow,
    blue,
    brightBlue: blue,
    magenta,
    brightMagenta: magenta,
    cyan,
    brightCyan: cyan,
  }
  probe.remove()
  return theme
}
