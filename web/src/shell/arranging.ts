/**
 * The lines of a list the person puts in order: the bots, the groups and the apps of the menu, and
 * the accounts that wait their turn. A list is read from the page: each line that moves is an `li`
 * with its id in `data-arrange`, and one without it, such as the main bot, never moves. What is
 * dragged of a line is its link, or what is marked `data-line`.
 */
import { takesDrop } from '../lib/drop'
import type { Arrangeable, CliEngine, Move } from '../lib/protocol'
import './held.css'

/** The accounts of each tool are a list of their own: none is let go among those of the other. */
export type Listed = Arrangeable | `account-${CliEngine}`

const LINE = ':scope > :is(a, [data-line])'

/** How long a finger holds a line before it opens what can be done with it. */
const HOLD_MS = 500
/** How far a finger may tremble and still be holding. */
const STILL_PX = 10

/**
 * Where one stands among those that move, ahead of which and whether pinned. `folder` is that of
 * its list, empty out of every folder and absent where there are none.
 */
export type Place = Move & { at: number; folder?: string }

const movable = (list: Element): HTMLElement[] => [...list.querySelectorAll<HTMLElement>(':scope > li[data-arrange]')]
const isPinned = (row: HTMLElement): boolean => row.dataset.pinned !== undefined

/** What the menu of a line offers. One that would change nothing is left out. */
export function movesOf(kind: Listed, row: HTMLElement) {
  const rows = movable(row.parentElement!)
  const at = rows.indexOf(row)
  const others = rows.filter((one) => one !== row)
  const pinned = isPinned(row)
  /** Among the others, ahead of the one in that position. */
  const to = (index: number, stays: boolean): Place => ({ at: index, before: others[index]?.dataset.arrange, pinned: stays })
  const top = others.filter(isPinned).length
  const above = rows[at - 1]
  const below = rows[at + 1]
  // The groups that are not pinned go by when they were last used: nothing else orders them.
  const free = kind !== 'group' || pinned
  return {
    pin: kind !== 'app' && !pinned ? to(top, true) : undefined,
    unpin: kind !== 'app' && pinned ? to(top, false) : undefined,
    up: free && above ? to(at - 1, kind === 'app' || isPinned(above)) : undefined,
    down: free && below && (kind !== 'group' || isPinned(below)) ? to(at + 1, kind === 'app' || isPinned(below)) : undefined,
  }
}

/** The position of a place counted from the top of the list, the lines that never move included. */
export function positionOf(row: HTMLElement, { at }: Place): number {
  const list = row.parentElement!
  const lead = [...list.children].indexOf(movable(list)[0]!)
  return at + lead + 1
}

let said: HTMLElement | undefined

/** Tells a screen reader what moved. */
export function say(text: string): void {
  said!.textContent = text
}

function listen(): void {
  if (said) return
  said = document.createElement('p')
  said.className = 'sr-only'
  said.setAttribute('role', 'status')
  document.body.append(said)
}

type Held = {
  kind: Listed
  row: HTMLElement
  /** The row as it follows the pointer, and the blue place where it would land. */
  ghost: HTMLElement
  spot: HTMLElement
  grab: { x: number; y: number }
  from: Place
  landing: Place
}

let held: Held | undefined

const dataOf = (kind: Listed): string => `application/x-anarchy-${kind}-order`

/** What a drag shows is drawn here, so the picture the browser would carry is an empty one. */
const nothing = (): HTMLCanvasElement => Object.assign(document.createElement('canvas'), { width: 1, height: 1 })

function follow({ clientX, clientY }: DragEvent): void {
  if (!held) return
  held.ghost.style.left = `${clientX - held.grab.x}px`
  held.ghost.style.top = `${clientY - held.grab.y}px`
}

function pick(kind: Listed, row: HTMLElement, event: DragEvent): void {
  const link = row.querySelector<HTMLElement>(LINE)!
  const box = link.getBoundingClientRect()
  event.dataTransfer!.setData(dataOf(kind), row.dataset.arrange!)
  event.dataTransfer!.setDragImage(nothing(), 0, 0)

  const ghost = link.cloneNode(true) as HTMLElement
  ghost.dataset.inHand = ''
  ghost.inert = true
  ghost.ariaHidden = 'true'
  Object.assign(ghost.style, { width: `${box.width}px`, height: `${box.height}px` })
  const spot = document.createElement('span')
  spot.dataset.spot = ''
  spot.className = `block flex-none border-[1.5px] border-blue bg-blue-soft ${kind === 'app' ? 'rounded-[18px]' : 'rounded-[14px]'}`
  spot.style.height = `${box.height}px`

  const rows = movable(row.parentElement!)
  const at = rows.indexOf(row)
  const folder = row.parentElement!.dataset.folder
  const from = { at, before: rows[at + 1]?.dataset.arrange, pinned: kind === 'app' || isPinned(row), folder }
  held = { kind, row, ghost, spot, grab: { x: event.clientX - box.left, y: event.clientY - box.top }, from, landing: from }
  document.body.append(ghost)
  follow(event)
  // Before the list, which keeps the event to itself.
  document.addEventListener('dragover', follow, true)
  // A browser gives up a drag whose line goes away while it starts.
  setTimeout(() => {
    if (held?.row !== row) return
    row.prepend(spot)
    row.dataset.held = ''
  })
}

function letGo(): void {
  if (!held) return
  document.removeEventListener('dragover', follow, true)
  held.ghost.remove()
  held.spot.remove()
  delete held.row.dataset.held
  held = undefined
}

/** Puts the blue place ahead of the line at `index` among the others, or after the last. */
function land(row: HTMLElement, others: HTMLElement[], index: number, pinned: boolean): void {
  const next = others[index]
  if (next) next.prepend(held!.spot)
  // With no other line that moves in the list, under the one the pointer is over.
  else (others.at(-1) ?? row).append(held!.spot)
  held!.landing = { at: index, before: next?.dataset.arrange, pinned, folder: row.parentElement!.dataset.folder }
}

/** Where what is held would land, by the line the pointer is over. */
function over(list: HTMLElement, event: DragEvent): void {
  if (!held || event.target === held.spot) return
  const rows = [...list.children] as HTMLElement[]
  const row = rows.find((one) => one.contains(event.target as Node))
  if (!row || row === held.row) return
  const { kind, from } = held
  const others = movable(list).filter((one) => one !== held!.row)
  if (row.dataset.arrange === undefined) {
    // Over the main bot, or home, is right under it; over the page of apps, the end.
    const ahead = others.length > 0 && rows.indexOf(row) < rows.indexOf(others[0]!)
    // A bot keeps its pin in a list that has no other.
    land(row, others, ahead ? 0 : others.length, others.length > 0 || from.pinned)
    return
  }
  const box = row.querySelector(LINE)!.getBoundingClientRect()
  const upper = event.clientY < box.top + box.height / 2
  const index = others.indexOf(row) + (upper ? 0 : 1)
  if (kind !== 'group') {
    land(row, others, index, kind === 'app' || isPinned(row))
    return
  }
  const top = others.filter(isPinned).length
  // With none pinned yet, above the first is where the pinned go.
  if (isPinned(row) || (top === 0 && upper && row === others[0])) land(row, others, index, true)
  else if (from.pinned) land(row, others, top, false)
  else {
    // Among those that go by their use there is nothing to choose: it stays where it was.
    held.row.prepend(held.spot)
    held.landing = from
  }
}

const lists = new WeakSet<HTMLElement>()
/** What each line does with where it was taken, and with the folder it was let go on. */
const taken = new WeakMap<HTMLElement, Pick<Line, 'moved' | 'shelved'>>()

type Line = {
  kind: Listed
  row: HTMLElement
  /** Whether it can be dragged: not on a phone, where the finger scrolls and holds. */
  drags: boolean
  open: (how: 'pointer' | 'keys') => void
  moved: (to: Place) => void
  /** Let go on the name of a folder, which only a bot can be. */
  shelved?: (folderId: string) => void
}

/**
 * Lifting the finger that opened a menu neither opens the line nor chooses what the menu put
 * under it, wherever the click of the lift lands. The next touch is meant.
 */
function swallowLift(): void {
  const until = new AbortController()
  const swallow = (event: MouseEvent): void => {
    // A key or a reader of the screen says no place pressed, and is meant.
    if (event.detail === 0) return
    event.preventDefault()
    event.stopPropagation()
    until.abort()
  }
  window.addEventListener('click', swallow, { capture: true, signal: until.signal })
  window.addEventListener('pointerdown', () => until.abort(), { capture: true, signal: until.signal })
}

/** Lets a line be dragged and open what can be done with it, until the function returned is called. */
export function wire({ kind, row, drags, open, moved, shelved }: Line): () => void {
  listen()
  const events = new AbortController()
  const { signal } = events
  const on = <K extends keyof HTMLElementEventMap>(type: K, listener: (event: HTMLElementEventMap[K]) => void, capture = false) =>
    row.addEventListener(type, listener, { signal, capture })
  const list = row.parentElement!
  const link = row.querySelector<HTMLElement>(LINE)!
  link.draggable = drags

  taken.set(row, { moved, shelved })
  // A bot goes from folder to folder, and out to a list that may hold no line that moves.
  const zones = list.dataset.folder === undefined ? [list] : list.closest('nav')!.querySelectorAll<HTMLElement>('ul[data-folder]')
  for (const zone of zones) {
    if (lists.has(zone)) continue
    lists.add(zone)
    takesDrop(zone, dataOf(kind), () => commit(), new AbortController().signal, (event) => over(zone, event))
  }
  on('dragstart', (event) => drags && pick(kind, row, event))
  on('dragend', letGo)

  /** In the menu itself, which lives in the line, nothing of this holds. */
  const inMenu = (event: Event): boolean => (event.target as Element).closest('[popover]') !== null
  let timer: ReturnType<typeof setTimeout> | undefined
  let start = { x: 0, y: 0 }
  let finger = false
  let opened = false
  const release = () => clearTimeout(timer)
  const hold = () => {
    release()
    if (opened) return
    opened = true
    swallowLift()
    open('pointer')
  }
  on('pointerdown', (event) => {
    release()
    opened = false
    finger = event.pointerType === 'touch'
    if (!finger || inMenu(event)) return
    start = { x: event.clientX, y: event.clientY }
    timer = setTimeout(hold, HOLD_MS)
  })
  on('pointermove', (event) => {
    if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > STILL_PX) release()
  })
  on('pointerup', release)
  on('pointercancel', release)
  on('contextmenu', (event) => {
    event.preventDefault()
    if (inMenu(event)) return
    if (finger) hold()
    // Where the menu of the button comes as it goes down, lifting it would close ours at once.
    else if (event.buttons) window.addEventListener('pointerup', () => setTimeout(() => open('pointer')), { once: true, signal })
    else open('pointer')
  })
  on('keydown', (event) => {
    if (event.key !== 'ContextMenu' && !(event.shiftKey && event.key === 'F10')) return
    event.preventDefault()
    finger = false
    open('keys')
  })

  return () => {
    release()
    events.abort()
    taken.delete(row)
    if (held?.row === row) letGo()
  }
}

function commit(): void {
  if (!held) return
  const { row, from, landing } = held
  const { before, pinned, folder } = from
  if (landing.before !== before || landing.pinned !== pinned || landing.folder !== folder) taken.get(row)?.moved(landing)
}

/** The name of a folder, which takes the bot let go on it. */
export function takesBot(folderId: string) {
  return (element: HTMLElement) => {
    const events = new AbortController()
    takesDrop(element, dataOf('bot'), () => held && taken.get(held.row)?.shelved?.(folderId), events.signal)
    return () => events.abort()
  }
}
