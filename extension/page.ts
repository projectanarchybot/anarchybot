/**
 * What runs in the tab the person gave, in a world of its own: tells what the page holds, does
 * what was asked and says when the person uses it. Nothing the page holds is run, only read.
 */
import fill from '../crates/browser/src/fill.js?function'
import video from '../crates/browser/src/video.js?function'
import type { LastPressed, TabDone, TabNode, TabPage, TabVideo, TabWanted } from '../web/src/lib/protocol'
import { forbidden, secretWords } from './forbidden'

/** What the panel says to this script. `hold` begins the watch for the person, `show` ends a picture. */
export type ToPage = { kind: 'hold' } | { kind: 'release' } | { kind: 'show' } | TabWanted
export type FromPage = TabPage | TabDone | LastPressed | TabVideo | { still: boolean }

/** The most of a page that is told. */
const MOST_NODES = 20_000
const SKIPPED = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'LINK', 'META'])
const NOT_TYPED = new Set(['submit', 'button', 'reset', 'checkbox', 'radio', 'image', 'file', 'hidden'])
const DONE: TabDone = { done: true }
const refused = (why: NonNullable<Extract<TabDone, { done: false }>['why']>): TabDone => ({ done: false, why })

function tab(): (message: ToPage) => FromPage | Promise<TabVideo> {
  const ids = new WeakMap<Node, number>()
  const nodes = new Map<number, WeakRef<Node>>()
  /** Fields of the person, which stay so even shown as text. */
  const secrets = new WeakSet<Element>()
  const watched = new WeakSet<Document>()
  let hidden: { element: HTMLElement; style: string | null; set: string | null }[] = []
  let next = 1
  let held = false
  let told = 0

  const idOf = (node: Node): number => {
    let id = ids.get(node)
    if (id === undefined) {
      id = next++
      ids.set(node, id)
      nodes.set(id, new WeakRef(node))
    }
    return id
  }

  const elementOf = (id: number): HTMLElement | undefined => {
    const node = nodes.get(id)?.deref()
    return node?.isConnected && node.nodeType === Node.ELEMENT_NODE ? (node as HTMLElement) : undefined
  }

  // Events made by a script are not trusted: only what the person does is.
  const touched = (event: globalThis.Event) => {
    if (!held || !event.isTrusted || Date.now() - told < 1000) return
    told = Date.now()
    void chrome.runtime.sendMessage({ type: 'touched' }).catch(() => {})
  }
  const watch = (page: Document) => {
    if (watched.has(page)) return
    watched.add(page)
    for (const type of ['pointerdown', 'keydown', 'wheel', 'touchstart']) page.addEventListener(type, touched, { capture: true, passive: true })
  }

  const isTypedIn = (element: Element): boolean => {
    if (element.tagName === 'TEXTAREA' || element.tagName === 'SELECT') return true
    if (element.tagName === 'INPUT') return !NOT_TYPED.has((element.getAttribute('type') ?? '').toLowerCase())
    return ['', 'true'].includes(element.getAttribute('contenteditable') ?? 'no')
  }

  const isSecret = (element: Element): boolean => {
    if (secrets.has(element)) return true
    if (!isTypedIn(element)) return false
    const labels = [...((element as HTMLInputElement).labels ?? [])].map((label) => label.textContent)
    const described = [...['name', 'id', 'placeholder', 'aria-label', 'title'].map((name) => element.getAttribute(name)), ...labels].join('\n')
    const password = element.getAttribute('type')?.toLowerCase() === 'password'
    if (!password && !secretWords(element.getAttribute('autocomplete') ?? '', described)) return false
    secrets.add(element)
    return true
  }

  const statesOf = (element: Element): NonNullable<TabNode['states']> => {
    const field = element as HTMLInputElement & HTMLOptionElement
    const states: NonNullable<TabNode['states']> = []
    if ((field.type === 'checkbox' || field.type === 'radio') && field.checked) states.push('checked')
    if (element.matches(':disabled')) states.push('disabled')
    if (field.required === true) states.push('required')
    if (element.getAttribute('aria-expanded') === 'true' || (element.tagName === 'DETAILS' && (element as HTMLDetailsElement).open)) states.push('expanded')
    if (element.getAttribute('aria-selected') === 'true' || (element.tagName === 'OPTION' && field.selected)) states.push('selected')
    return states
  }

  const valueOf = (element: Element): string | undefined => {
    if (element.tagName === 'SELECT') return [...(element as HTMLSelectElement).selectedOptions].map((one) => one.label).join(', ')
    const field = element as HTMLInputElement
    const typed = element.tagName === 'TEXTAREA' || (element.tagName === 'INPUT' && !['file', 'hidden', 'password'].includes(field.type))
    return typed && !isSecret(element) ? field.value : undefined
  }

  /** Whether anything of an element is drawn. An option has no box of its own, and is read anyway. */
  const drawn = (element: Element, style: CSSStyleDeclaration): boolean =>
    style.display === 'contents' || ['OPTION', 'OPTGROUP'].includes(element.tagName) || element.checkVisibility()

  const boundsOf = (box: DOMRect, view: Window): TabNode['bounds'] => [box.x + view.scrollX, box.y + view.scrollY, box.width, box.height]

  const snapshot = (styles: string[]): TabPage => {
    const list: TabNode[] = []
    const waiting: [Node, number | undefined][] = [[document, undefined]]
    while (waiting.length > 0 && list.length < MOST_NODES) {
      const [node, parent] = waiting.pop()!
      const view = (node.ownerDocument ?? (node as Document)).defaultView
      if (!view) continue
      const entry: TabNode = { id: idOf(node), parent, name: node.nodeName }
      let inside: Node[] = [...node.childNodes]
      if (node.nodeType === Node.TEXT_NODE) {
        entry.text = node.nodeValue ?? ''
        if (!entry.text.trim()) continue
        const range = node.ownerDocument!.createRange()
        range.selectNodeContents(node)
        const box = range.getBoundingClientRect()
        if (box.width || box.height) entry.bounds = boundsOf(box, view)
      } else if (node.nodeType === Node.ELEMENT_NODE) {
        const element = node as Element
        if (SKIPPED.has(element.tagName)) continue
        const style = view.getComputedStyle(element)
        if (!drawn(element, style)) continue
        entry.attributes = [...element.attributes].flatMap((one) => (one.name === 'value' && isSecret(element) ? [] : [one.name, one.value]))
        entry.value = valueOf(element)
        entry.states = statesOf(element)
        entry.style = styles.map((name) => style.getPropertyValue(name))
        const box = element.getBoundingClientRect()
        if (element.getClientRects().length > 0) entry.bounds = boundsOf(box, view)
        // What is typed in a field of the person is not text to read.
        if (isSecret(element)) inside = []
        if (element.shadowRoot) inside.push(element.shadowRoot)
        const frame = (element as HTMLIFrameElement).contentDocument
        if (element.tagName === 'IFRAME' && frame) {
          watch(frame)
          inside = [frame]
        }
      } else if (node.nodeType !== Node.DOCUMENT_NODE && node.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) {
        continue
      }
      const place = list.push(entry) - 1
      // Taken from the end, so put in backwards to keep the order of the page.
      for (let at = inside.length - 1; at >= 0; at--) waiting.push([inside[at]!, place])
    }
    const focused = deepActive()
    return { url: location.href, title: document.title, nodes: list, focused: focused ? idOf(focused) : undefined }
  }

  /** The focused element, through shadows and frames of the site. */
  const deepActive = (): HTMLElement | undefined => {
    let element = document.activeElement as HTMLElement | null
    for (;;) {
      const inner = (element?.shadowRoot?.activeElement ?? (element as HTMLIFrameElement | null)?.contentDocument?.activeElement) as HTMLElement | null | undefined
      if (!inner || inner === (element as HTMLIFrameElement).contentDocument?.body) return element ?? undefined
      element = inner
    }
  }

  /** Whether a press at the middle of an element would reach it. */
  const reached = (element: HTMLElement): HTMLElement | undefined => {
    const box = element.getBoundingClientRect()
    const root = element.getRootNode() as Document | ShadowRoot
    const hit = root.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2) as HTMLElement | null
    if (!hit) return undefined
    const labels = [...((element as HTMLInputElement).labels ?? [])]
    return element.contains(hit) || hit.contains(element) || labels.some((label) => label.contains(hit)) ? hit : undefined
  }

  const click = (element: HTMLElement): TabDone => {
    element.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' })
    const box = element.getBoundingClientRect()
    if (!element.checkVisibility({ visibilityProperty: true }) || box.width === 0 || box.height === 0) return refused('hidden')
    const hit = reached(element)
    if (!hit) return refused('covered')
    // A holder of what is to be pressed is hit at what is inside it.
    const target = element.contains(hit) ? hit : element
    const at = { bubbles: true, cancelable: true, composed: true, clientX: box.x + box.width / 2, clientY: box.y + box.height / 2, button: 0 }
    target.dispatchEvent(new PointerEvent('pointerdown', at))
    target.dispatchEvent(new MouseEvent('mousedown', at))
    element.focus({ preventScroll: true })
    target.dispatchEvent(new PointerEvent('pointerup', at))
    target.dispatchEvent(new MouseEvent('mouseup', at))
    target.click()
    return DONE
  }

  const changed = (element: Element) => {
    element.dispatchEvent(new InputEvent('input', { bubbles: true, composed: true, inputType: 'insertText' }))
    element.dispatchEvent(new Event('change', { bubbles: true }))
  }

  const keyed = (target: Element, type: 'keydown' | 'keyup', key: string): boolean =>
    target.dispatchEvent(new KeyboardEvent(type, { key: key === 'Space' ? ' ' : key, code: key, bubbles: true, cancelable: true, composed: true }))

  /** What Enter does in a field of a form, which a made event does not. */
  const submit = (field: HTMLElement) => (field as HTMLInputElement).form?.requestSubmit()

  const type = (element: HTMLElement, text: string, sends: boolean): TabDone => {
    if (isSecret(element)) return refused('secret')
    if (!isTypedIn(element) || element.tagName === 'SELECT' || element.matches(':disabled, [readonly]')) return refused('field')
    element.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' })
    element.focus({ preventScroll: true })
    // Looked at again: what a page does on focus may move it, or change the field.
    if (deepActive() !== element) return refused('field')
    if (isSecret(element)) return refused('secret')
    if (element.tagName === 'INPUT' || element.tagName === 'TEXTAREA') {
      const kind = element.tagName === 'INPUT' ? element.ownerDocument.defaultView!.HTMLInputElement : element.ownerDocument.defaultView!.HTMLTextAreaElement
      // Set past what the page put over it, so that its own code hears of the change.
      Object.getOwnPropertyDescriptor(kind.prototype, 'value')!.set!.call(element, text)
      changed(element)
    } else {
      element.ownerDocument.execCommand('selectAll')
      element.ownerDocument.execCommand('insertText', false, text)
    }
    if (sends && keyed(element, 'keydown', 'Enter')) submit(element)
    if (sends) keyed(element, 'keyup', 'Enter')
    return DONE
  }

  const choose = (element: HTMLElement, wanted: string): TabDone => {
    if (isSecret(element)) return refused('secret')
    if (element.tagName !== 'SELECT') return refused('field')
    const options = [...(element as HTMLSelectElement).options]
    const found = options.find((one) => one.label.trim() === wanted || one.value === wanted)
    if (!found) return { done: false, options: options.slice(0, 30).map((one) => one.label.trim()) }
    ;(element as HTMLSelectElement).value = found.value
    changed(element)
    return DONE
  }

  const scrollable = (element: Element | null): Element | undefined => {
    for (let at = element; at && at !== document.documentElement && at !== document.body; at = at.parentElement) {
      if (at.scrollHeight > at.clientHeight && /auto|scroll/.test(getComputedStyle(at).overflowY)) return at
    }
    return undefined
  }

  const scroll = (share: number) => {
    const by = { top: innerHeight * share, behavior: 'instant' as const }
    const page = document.scrollingElement
    const inner = page && page.scrollHeight > innerHeight ? undefined : scrollable(document.elementFromPoint(innerWidth / 2, innerHeight / 2))
    if (inner) inner.scrollBy(by)
    else scrollBy(by)
  }

  /** What a key does by itself, which a made event does not. */
  const press = (key: string): TabDone => {
    const target = deepActive() ?? document.body
    if (isSecret(target) && key !== 'Tab' && key !== 'Escape') return refused('secret')
    const goes = keyed(target, 'keydown', key)
    const pressed = target.matches('button, a[href], summary, input[type=submit], input[type=button], input[type=checkbox], input[type=radio]')
    const typing = isTypedIn(target)
    if (goes && key === 'Enter') {
      if (pressed) target.click()
      else if (target.tagName === 'INPUT') submit(target)
    } else if (goes && key === 'Space' && pressed) {
      target.click()
    } else if (goes && key === 'Tab') {
      const order = [...document.querySelectorAll<HTMLElement>('a[href], button, input, select, textarea, [tabindex]')].filter(
        (one) => one.tabIndex >= 0 && !one.matches(':disabled') && one.checkVisibility({ visibilityProperty: true }),
      )
      order[(order.indexOf(target) + 1) % order.length]?.focus()
    } else if (goes && !typing) {
      const share = { PageDown: 0.8, PageUp: -0.8, ArrowDown: 0.1, ArrowUp: -0.1, End: 100, Home: -100 }[key]
      if (share !== undefined) scroll(share)
    }
    keyed(target, 'keyup', key)
    return DONE
  }

  /** Leaves what must not be seen out of the picture, until `show`. */
  const hide = (wanted: number[]) => {
    const all = [...wanted.map(elementOf), ...document.querySelectorAll<HTMLElement>('input[type=password]')]
    hidden = [...new Set(all)].flatMap((element) => {
      if (!element) return []
      const style = element.getAttribute('style')
      element.style.setProperty('transition', 'none', 'important')
      // Nothing inside can show itself through an ancestor that is clear.
      element.style.setProperty('opacity', '0', 'important')
      return [{ element, style, set: element.getAttribute('style') }]
    })
  }

  /** Brings back what was hidden, and says whether the page left it so while it was pictured. */
  const show = (): boolean => {
    let still = true
    for (const { element, style, set } of hidden) {
      still &&= element.getAttribute('style') === set
      if (style === null) element.removeAttribute('style')
      else element.setAttribute('style', style)
    }
    hidden = []
    return still
  }

  const on = (node: number, act: (element: HTMLElement) => TabDone): TabDone => {
    const element = elementOf(node)
    return element ? act(element) : refused('gone')
  }

  /** What still works at a page no bot is let into: the letting go of it. */
  const ALWAYS = new Set<ToPage['kind']>(['release', 'show'])

  watch(document)
  return (message) => {
    // Refused here too, before the panel or the server hear the page went there.
    if (!ALWAYS.has(message.kind) && forbidden(location.href)) {
      return message.kind === 'snapshot' ? { url: location.href, title: '', nodes: [] } : refused('gone')
    }
    switch (message.kind) {
      case 'hold':
        held = true
        return DONE
      case 'release':
        held = false
        return DONE
      case 'snapshot':
        return snapshot(message.styles)
      case 'click':
        return on(message.node, click)
      case 'type':
        return on(message.node, (element) => type(element, message.text, message.submit))
      case 'choose':
        return on(message.node, (element) => choose(element, message.option))
      case 'press':
        return press(message.key)
      case 'scroll':
        scroll(message.down ? 0.8 : -0.8)
        return DONE
      case 'back':
        if (history.length <= 1) return refused('back')
        history.back()
        return DONE
      case 'open':
        location.assign(message.url)
        return DONE
      case 'last': {
        const button = elementOf(message.node)
        return button ? (fill({ want: 'last' }, button) as LastPressed) : { fields: [], totals: [], state: '' }
      }
      case 'video':
        return video(message.spec) as Promise<TabVideo>
      case 'picture':
        hide(message.hide)
        return DONE
      case 'show':
        return { still: show() }
    }
  }
}

// Injected again after each page of the site, and only once in each.
const world = globalThis as typeof globalThis & { anarchyTab?: true }
if (!world.anarchyTab) {
  world.anarchyTab = true
  const handle = tab()
  chrome.runtime.onMessage.addListener((message, sender, respond) => {
    if (sender.id !== chrome.runtime.id) return
    const answer = handle(message as ToPage)
    if (!(answer instanceof Promise)) return void respond(answer)
    void answer.then(respond)
    // The channel is kept open for the answer that comes later.
    return true
  })
}
