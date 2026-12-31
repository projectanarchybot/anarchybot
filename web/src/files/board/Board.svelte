<script lang="ts">
  import { tick, untrack } from 'svelte'
  import { useApp } from '../../lib/app.svelte'
  import { Asking } from '../../lib/asking.svelte'
  import { stemOf } from '../../lib/media'
  import { t } from '../../lib/page-texts'
  import { smallPicture } from '../../lib/picture'
  import type { BoardView, FileEntry, BoardPiece, BoardTone, Workspace } from '../../lib/protocol'
  import { why } from '../../lib/refusal'
  import { newId } from '../../lib/route'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Icon from '../../ui/Icon.svelte'
  import IconButton from '../../ui/IconButton.svelte'
  import { more } from '../../ui/moreIcons'
  import { addressOf, authorName, titleOf } from '../describe'
  import { apart, between, keeping } from '../touches'
  import { keepPicture } from './keepPicture'
  import { changed, extent, merged, nextTo, NOTE_SIZE, noteAt, recognized, STEPS, undoOf, type Arrow, type Change, type Point } from './model'
  import ToThings from './ToThings.svelte'

  type Props = { workspace: Workspace; file: FileEntry }
  let { workspace, file }: Props = $props()

  const app = useApp()
  const adding = new Asking()

  /** How often what the others did is asked for. */
  const EVERY_MS = 1500
  /** Where the pointer was is told while it moved this lately. */
  const SEEN_MS = 8000
  const NEAREST = 0.1
  const FARTHEST = 4
  const NUDGE = 8
  /** A press that moves less than this is a touch, and not a drag. */
  const SLIP = 4
  const HISTORY = 100
  /** Once it stops moving, the board is drawn again at its size. */
  const SETTLED_MS = 200
  const TWICE_MS = 400
  const WORDS = 1000
  const PICTURE_SIDE = 1600
  const PICTURE_BYTES = 1_500_000
  /** A picture arrives no bigger than this on the board. */
  const PICTURE_SHOWN = 240

  const TONES: Record<BoardTone, string> = {
    amber: 'bg-yellow-soft text-yellow-ink',
    pink: 'bg-pink-soft text-pink-ink',
    blue: 'bg-blue-soft text-blue-ink',
    green: 'bg-green-soft text-green-ink',
    violet: 'bg-violet-soft text-violet-ink',
    orange: 'bg-orange-soft text-orange-ink',
    plain: 'border border-line bg-card text-ink',
  }
  const INKS: Record<BoardTone, string> = {
    amber: 'text-yellow-ink',
    pink: 'text-pink-ink',
    blue: 'text-blue-ink',
    green: 'text-green-ink',
    violet: 'text-violet-ink',
    orange: 'text-orange-ink',
    plain: 'text-ink',
  }
  const NOTE_TONES: BoardTone[] = ['amber', 'pink', 'blue', 'green']

  let pieces = $state.raw<BoardPiece[]>([])
  let loaded = $state(false)
  let writable = $state(false)
  let here = $state.raw<BoardView['here']>([])
  let pictures = $state.raw(new Map<string, boolean>())
  let readFailure = $state<string>()
  let sendFailure = $state<string>()
  let tool = $state<'move' | 'draw'>('move')
  let focused = $state<string>()
  let grabbed = $state<string>()
  let editing = $state<string>()
  let words = $state('')
  let undone = $state.raw<Change[]>([])
  let done = $state.raw<Change[]>([])
  let told = $state('')
  let turning = $state(false)

  let area = $state<HTMLElement>()
  let world = $state<HTMLElement>()
  let ink = $state<SVGPolylineElement>()
  let chooser = $state<HTMLInputElement>()

  const canChange = $derived(writable && app.participates)
  const selected = $derived(pieces.find((piece) => piece.id === focused))
  const hintId = $props.id()

  // What moves with the finger is written straight on the elements, and not kept in state: a
  // board of thousands of pieces is not looked through at each movement.
  const view = { x: 0, y: 0, k: 1 }
  let version: number | undefined
  let pointer: (Point & { at: number }) | undefined
  const unsent = new Map<string, number>()
  let sending: Promise<unknown> = Promise.resolve()

  let settling: ReturnType<typeof setTimeout> | undefined
  /** While it moves the board is one picture, moved whole; left like that, a closer look would be blurred. */
  function paint() {
    if (!world) return
    world.style.willChange = 'transform'
    world.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.k})`
    clearTimeout(settling)
    settling = setTimeout(() => world && (world.style.willChange = ''), SETTLED_MS)
  }

  const element = (id: string) => world?.querySelector<HTMLElement>(`[data-id="${id}"]`)

  async function load() {
    try {
      const seen = pointer && Date.now() - pointer.at < SEEN_MS ? ([Math.round(pointer.x), Math.round(pointer.y)] as [number, number]) : undefined
      const board = await app.ask({ type: 'fileBoard', fileId: file.id, since: version, at: seen })
      version = board.version
      writable = board.writable
      here = board.here
      if (board.full || board.pieces.length > 0 || board.removed.length > 0) {
        const held = new Set([...unsent.keys(), gesture?.kind === 'piece' ? gesture.piece.id : '', grabbed ?? '', editing ?? ''])
        pieces = merged(pieces, board, held)
        pictures = new Map([...pictures, ...board.pictures.map((one) => [one.id, one.inConversation] as const)])
      }
      loaded = true
      readFailure = undefined
    } catch (error) {
      readFailure = why(error)
    }
  }

  $effect(() => {
    let alive = true
    let timer: ReturnType<typeof setTimeout>
    const turn = async () => {
      if (document.visibilityState === 'visible') await load()
      if (alive) timer = setTimeout(() => void turn(), EVERY_MS)
    }
    untrack(() => void turn())
    return () => {
      alive = false
      clearTimeout(timer)
    }
  })

  /** Tells the server, one change after the other, so that they arrive in the order made. */
  function send(change: Change) {
    const ids = [...change.put.map((piece) => piece.id), ...change.removed]
    for (const id of ids) unsent.set(id, (unsent.get(id) ?? 0) + 1)
    sending = sending
      .then(() => app.ask({ type: 'changeBoard', fileId: file.id, put: change.put, removed: change.removed }))
      .then(
        () => (sendFailure = undefined),
        (error: unknown) => {
          sendFailure = why(error)
          // The whole board again: what was not kept leaves the screen.
          version = undefined
        },
      )
      .finally(() => {
        for (const id of ids) {
          const left = unsent.get(id)! - 1
          if (left > 0) unsent.set(id, left)
          else unsent.delete(id)
        }
      })
  }

  function apply(change: Change) {
    pieces = changed(pieces, change)
    send(change)
  }

  /** A change of the person, which can be taken back. */
  function make(change: Change) {
    done = [...done.slice(1 - HISTORY), undoOf(pieces, change)]
    undone = []
    apply(change)
  }

  const put = (piece: BoardPiece) => make({ put: [piece], removed: [] })

  function takeBack() {
    const change = done.at(-1)
    if (!change) return
    done = done.slice(0, -1)
    undone = [...undone, undoOf(pieces, change)]
    apply(change)
  }

  function again() {
    const change = undone.at(-1)
    if (!change) return
    undone = undone.slice(0, -1)
    done = [...done, undoOf(pieces, change)]
    apply(change)
  }

  function nameOf(piece: BoardPiece): string {
    const kinds = { note: t.whiteboard.note, box: t.whiteboard.box, line: t.whiteboard.line, draw: t.whiteboard.drawing, picture: t.whiteboard.picture }
    return t.whiteboard.piece(kinds[piece.kind], piece.text ?? '')
  }

  /** The points of a line or a drawing, counted from the corner of the room it takes. */
  function path(piece: BoardPiece, left: number, top: number): string {
    let written = ''
    for (let at = 0; at + 1 < (piece.points?.length ?? 0); at += 2) written += `${piece.x + piece.points![at]! - left},${piece.y + piece.points![at + 1]! - top} `
    return written
  }

  const pictureOf = (id: string) => `${addressOf({ id, conversationId: pictures.get(id) ? file.conversationId : undefined })}?side=${PICTURE_SHOWN * 3}`

  /** The middle of what is seen, on the board. */
  const centre = (): Point => ({ x: ((area?.clientWidth ?? 0) / 2 - view.x) / view.k, y: ((area?.clientHeight ?? 0) / 2 - view.y) / view.k })

  /** Brings a piece into sight when an arrow led out of it. */
  function reveal(piece: BoardPiece) {
    const box = extent(piece)
    const x = view.x + (box.left + box.width / 2) * view.k
    const y = view.y + (box.top + box.height / 2) * view.k
    const width = area?.clientWidth ?? 0
    const height = area?.clientHeight ?? 0
    if (x > 0 && x < width && y > 0 && y < height) return
    view.x += width / 2 - x
    view.y += height / 2 - y
    paint()
  }

  async function goTo(piece: BoardPiece | undefined) {
    focused = piece?.id
    if (!piece) return area?.focus()
    await tick()
    reveal(piece)
    element(piece.id)?.focus({ preventScroll: true })
  }

  async function edit(piece: BoardPiece) {
    if (!canChange || (piece.kind !== 'note' && piece.kind !== 'box')) return
    words = piece.text ?? ''
    editing = piece.id
  }

  function written() {
    const piece = pieces.find((one) => one.id === editing)
    editing = undefined
    if (piece && words !== (piece.text ?? '')) put({ ...piece, text: words })
  }

  async function addNote() {
    const at = noteAt(pieces, centre())
    const piece: BoardPiece = { id: newId(), kind: 'note', ...at, ...NOTE_SIZE, tone: NOTE_TONES[pieces.length % NOTE_TONES.length]!, text: '' }
    put(piece)
    tool = 'move'
    focused = piece.id
    await edit(piece)
  }

  function addShape(kind: 'box' | 'line') {
    const { x, y } = centre()
    const at = { x: Math.round(x - 60), y: Math.round(y - (kind === 'box' ? 40 : 0)) }
    const piece: BoardPiece = kind === 'box' ? { id: newId(), kind, ...at, w: 120, h: 80, tone: 'plain' } : { id: newId(), kind, ...at, tone: 'plain', points: [0, 0, 120, 0] }
    put(piece)
    void goTo(piece)
  }

  function remove(piece: BoardPiece) {
    const near = nextTo(pieces, piece, 'ArrowLeft') ?? nextTo(pieces, piece, 'ArrowRight') ?? nextTo(pieces, piece, 'ArrowUp') ?? nextTo(pieces, piece, 'ArrowDown')
    grabbed = undefined
    make({ put: [], removed: [piece.id] })
    void goTo(near)
  }

  async function addPicture(chosen: File) {
    await adding.run(async () => {
      const bitmap = await createImageBitmap(chosen, { imageOrientation: 'from-image' }).catch(() => undefined)
      const small = bitmap && (await smallPicture(bitmap, bitmap.width, bitmap.height, PICTURE_SIDE, PICTURE_BYTES))
      if (!bitmap || !small) {
        sendFailure = t.whiteboard.badPhoto
        return
      }
      const fits = Math.min(1, PICTURE_SHOWN / Math.max(bitmap.width, bitmap.height))
      const w = Math.max(1, Math.round(bitmap.width * fits))
      const h = Math.max(1, Math.round(bitmap.height * fits))
      bitmap.close()
      const id = await keepPicture(app, new File([small], `${stemOf(chosen.name)}.jpg`, { type: small.type }), file.conversationId)
      pictures = new Map(pictures).set(id, file.conversationId !== undefined)
      const { x, y } = centre()
      put({ id: newId(), kind: 'picture', x: Math.round(x - w / 2), y: Math.round(y - h / 2), w, h, tone: 'plain', picture: id })
    })
  }

  type Gesture =
    | { kind: 'piece'; piece: BoardPiece; element: HTMLElement; from: Point; by: Point; moved: boolean }
    | { kind: 'pan'; last: Point }
    | { kind: 'stroke'; points: Point[] }
    | { kind: 'pinch' }
  let gesture: Gesture | undefined
  const pointers = new Map<number, Point>()
  let frame: DOMRect
  /** The last piece touched, so that a second touch right after writes in it. */
  let touched: { id: string; at: number } | undefined

  const onScreen = (event: { clientX: number; clientY: number }): Point => ({ x: event.clientX - frame.left, y: event.clientY - frame.top })
  const onBoard = ({ x, y }: Point): Point => ({ x: (x - view.x) / view.k, y: (y - view.y) / view.k })

  /** Puts back what a drag that was given up had moved. */
  function letGo() {
    if (gesture?.kind === 'piece') {
      const box = extent(gesture.piece)
      gesture.element.style.transform = `translate(${box.left}px, ${box.top}px)`
    }
    ink?.setAttribute('points', '')
    gesture = undefined
  }

  function down(event: PointerEvent) {
    if (event.button !== 0 || (event.target as HTMLElement).closest('textarea')) return
    frame = area!.getBoundingClientRect()
    area!.setPointerCapture(event.pointerId)
    const point = onScreen(event)
    pointers.set(event.pointerId, point)
    if (pointers.size > 1) {
      letGo()
      gesture = { kind: 'pinch' }
      return
    }
    const at = (event.target as HTMLElement).closest<HTMLElement>('[data-id]')
    const piece = at && pieces.find((one) => one.id === at.dataset.id)
    if (tool === 'draw' && canChange) gesture = { kind: 'stroke', points: [onBoard(point)] }
    else if (piece) {
      // The default would take the focus to the board.
      event.preventDefault()
      focused = piece.id
      at.focus({ preventScroll: true })
      gesture = { kind: 'piece', piece, element: at, from: point, by: { x: 0, y: 0 }, moved: false }
    } else {
      focused = undefined
      gesture = { kind: 'pan', last: point }
    }
  }

  function move(event: PointerEvent) {
    // While nothing is pressed the board may have moved on the page.
    if (!gesture) frame = area!.getBoundingClientRect()
    const point = onScreen(event)
    pointer = { ...onBoard(point), at: Date.now() }
    const last = pointers.get(event.pointerId)
    if (!last || !gesture) return
    const before = [...pointers.values()]
    pointers.set(event.pointerId, point)
    if (gesture.kind === 'pinch') {
      const after = [...pointers.values()]
      if (after.length < 2) return
      const middle = between(after)
      bring(view.k * (apart(after) / (apart(before) || 1)), middle)
      view.x += middle.x - between(before).x
      view.y += middle.y - between(before).y
      paint()
    } else if (gesture.kind === 'pan') {
      view.x += point.x - gesture.last.x
      view.y += point.y - gesture.last.y
      gesture.last = point
      paint()
    } else if (gesture.kind === 'stroke') {
      gesture.points.push(onBoard(point))
      ink?.setAttribute('points', gesture.points.map(({ x, y }) => `${x},${y}`).join(' '))
    } else if (canChange) {
      gesture.by = { x: (point.x - gesture.from.x) / view.k, y: (point.y - gesture.from.y) / view.k }
      gesture.moved ||= Math.hypot(point.x - gesture.from.x, point.y - gesture.from.y) > SLIP
      if (!gesture.moved) return
      const box = extent(gesture.piece)
      gesture.element.style.transform = `translate(${box.left + gesture.by.x}px, ${box.top + gesture.by.y}px)`
    }
  }

  function up(event: PointerEvent) {
    if (!pointers.delete(event.pointerId)) return
    const ended = gesture
    if (event.type === 'pointercancel') return letGo()
    if (pointers.size > 0) return
    gesture = undefined
    if (ended?.kind === 'piece' && ended.moved) {
      const { piece, by } = ended
      // As it is now, with what others wrote on it meanwhile.
      const now = pieces.find((one) => one.id === piece.id) ?? piece
      put({ ...now, x: Math.round(piece.x + by.x), y: Math.round(piece.y + by.y) })
    } else if (ended?.kind === 'piece') {
      // The press is taken by the board, so the browser tells it of no double click on a piece.
      if (touched?.id === ended.piece.id && event.timeStamp - touched.at < TWICE_MS) void edit(ended.piece)
      touched = { id: ended.piece.id, at: event.timeStamp }
    } else if (ended?.kind === 'stroke') {
      ink?.setAttribute('points', '')
      if (ended.points.length > 1) put({ id: newId(), tone: 'plain', ...recognized(ended.points) })
    }
  }

  /** Brings the board to a size, keeping what is at `on` where it is. */
  function bring(scale: number, on: Point) {
    const k = Math.min(FARTHEST, Math.max(NEAREST, scale))
    Object.assign(view, keeping(view, k / view.k, on), { k })
  }

  const zoom = (by: number) => {
    bring(view.k * by, { x: (area?.clientWidth ?? 0) / 2, y: (area?.clientHeight ?? 0) / 2 })
    paint()
  }

  /** The wheel is heard so that the page behind stays where it is. */
  function wheeled(node: HTMLElement) {
    const turned = (event: WheelEvent) => {
      event.preventDefault()
      if (event.ctrlKey) {
        frame = node.getBoundingClientRect()
        bring(view.k * Math.exp(-event.deltaY / 200), onScreen(event))
      } else {
        view.x -= event.deltaX
        view.y -= event.deltaY
      }
      paint()
    }
    node.addEventListener('wheel', turned, { passive: false })
    return () => node.removeEventListener('wheel', turned)
  }

  /** While a piece is picked up, the arrows carry it, and it is kept where it is dropped. */
  let carried: BoardPiece | undefined

  function pickUp(piece: BoardPiece) {
    grabbed = piece.id
    carried = piece
    told = t.whiteboard.grabbed
  }

  function drop(keep: boolean) {
    const now = pieces.find((one) => one.id === grabbed)
    const from = carried
    grabbed = undefined
    carried = undefined
    told = t.whiteboard.dropped
    if (!now || !from) return
    const moved = now.x !== from.x || now.y !== from.y
    // As it was first, so that taking back returns it there.
    pieces = changed(pieces, { put: [from], removed: [] })
    if (keep && moved) put(now)
  }

  function carry(arrow: Arrow, far: boolean) {
    const piece = pieces.find((one) => one.id === grabbed)
    if (!piece) return
    const by = far ? NUDGE * 5 : NUDGE
    const next = { ...piece, x: piece.x + STEPS[arrow].x * by, y: piece.y + STEPS[arrow].y * by }
    pieces = changed(pieces, { put: [next], removed: [] })
    reveal(next)
  }

  function pressed(event: KeyboardEvent) {
    if (editing || (event.target as HTMLElement).closest('input, textarea')) return
    const piece = (event.target as HTMLElement).closest('[data-id]') ? selected : undefined
    const command = event.ctrlKey || event.metaKey
    const key = event.key.toLowerCase()
    if (command && (key === 'z' || key === 'y')) {
      if (key === 'y' || event.shiftKey) again()
      else takeBack()
    } else if (command || event.altKey) return
    else if (event.key in STEPS) {
      const arrow = event.key as Arrow
      if (grabbed) carry(arrow, event.shiftKey)
      else void goTo(piece ? (nextTo(pieces, piece, arrow) ?? piece) : (selected ?? pieces[0]))
    } else if (key === '+' || key === '=') zoom(1.2)
    else if (key === '-') zoom(1 / 1.2)
    else if (key === '0') {
      Object.assign(view, { x: 0, y: 0, k: 1 })
      paint()
    } else if (!canChange) return
    else if (key === 'n') void addNote()
    else if (key === 'b') addShape('box')
    else if (key === 'l') addShape('line')
    else if (!piece) return
    else if (key === ' ') grabbed ? drop(true) : pickUp(piece)
    else if (key === 'enter') grabbed ? drop(true) : void edit(piece)
    else if (key === 'escape' && grabbed) drop(false)
    else if (key === 'delete' || key === 'backspace') remove(piece)
    else return
    event.preventDefault()
    event.stopPropagation()
  }

  const focusField = (field: HTMLTextAreaElement) => field.focus()
</script>

<div class="flex min-h-0 flex-1 flex-col gap-3 px-4 pb-4 max-mid:px-3 max-mid:pb-3">
  {#if readFailure ?? sendFailure ?? adding.failure}<Alert>{readFailure ?? sendFailure ?? adding.failure}</Alert>{/if}
  <p class="sr-only" id={hintId}>{t.whiteboard.hint}</p>
  <p class="sr-only" role="status">{told}</p>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (the board is used with its own keys, which the hint tells) -->
  <div
    bind:this={area}
    class={['relative min-h-82 flex-1 touch-none overflow-hidden rounded-[18px] bg-field select-none', tool === 'draw' && 'cursor-crosshair']}
    role="application"
    tabindex="0"
    aria-label={t.whiteboard.name(titleOf(file.name))}
    aria-describedby={hintId}
    aria-busy={!loaded}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onkeydown={pressed}
    onfocusout={(event) => {
      // Who leaves with a piece picked up keeps it where it is.
      if (grabbed && (event.relatedTarget as HTMLElement | null)?.dataset.id !== grabbed) drop(true)
    }}
    {@attach wheeled}
  >
    <div bind:this={world} class="absolute top-0 left-0 origin-top-left">
      {#each pieces as piece (piece.id)}
        {const box = $derived(extent(piece))}
        {const stroked = $derived(piece.kind === 'line' || piece.kind === 'draw')}
        <div
          data-id={piece.id}
          role="button"
          tabindex="-1"
          aria-label={nameOf(piece)}
          aria-pressed={grabbed === piece.id}
          class={[
            'absolute top-0 left-0 [contain:layout_style]',
            piece.kind === 'note' && ['overflow-hidden rounded-[14px] p-3 text-13 leading-4.5 font-medium [overflow-wrap:anywhere] whitespace-pre-wrap', TONES[piece.tone]],
            piece.kind === 'box' && ['flex items-center justify-center overflow-hidden rounded-[14px] border-2 border-current p-2 text-center text-13 font-medium', INKS[piece.tone]],
            piece.kind === 'picture' && 'overflow-hidden rounded-[14px]',
            stroked && ['pointer-events-none', INKS[piece.tone]],
            grabbed === piece.id && 'shadow-lg ring-2 ring-blue',
          ]}
          style:transform="translate({box.left}px, {box.top}px)"
          style:width="{box.width}px"
          style:height="{box.height}px"
        >
          {#if stroked}
            {const points = $derived(path(piece, box.left, box.top))}
            <svg class="overflow-visible" width={Math.max(1, box.width)} height={Math.max(1, box.height)} aria-hidden="true">
              <polyline {points} fill="none" stroke="transparent" stroke-width="18" pointer-events="stroke" />
              <polyline {points} fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
            </svg>
          {:else if piece.kind === 'picture'}
            {#if pictures.has(piece.picture!)}
              <img class="pointer-events-none size-full object-cover" src={pictureOf(piece.picture!)} alt="" loading="lazy" decoding="async" draggable="false" />
            {:else}
              <span class="flex size-full items-center justify-center bg-card text-muted"><Icon name="image" size={24} /></span>
            {/if}
          {:else if piece.id !== editing}
            {piece.text}
          {/if}
        </div>
      {/each}

      {#if editing}
        {const piece = $derived(pieces.find((one) => one.id === editing))}
        {#if piece}
          <textarea
            class="absolute top-0 left-0 resize-none rounded-[14px] bg-transparent p-3 text-13 leading-4.5 font-medium outline-2 outline-blue {piece.kind === 'note' ? TONES[piece.tone] : INKS[piece.tone]}"
            style:transform="translate({piece.x}px, {piece.y}px)"
            style:width="{piece.w}px"
            style:height="{piece.h}px"
            aria-label={t.whiteboard.words}
            maxlength={WORDS}
            bind:value={words}
            {@attach focusField}
            onblur={written}
            onkeydown={(event) => {
              if (event.key !== 'Escape' && !(event.key === 'Enter' && (event.ctrlKey || event.metaKey))) return
              event.preventDefault()
              event.stopPropagation()
              const id = editing
              written()
              void goTo(pieces.find((one) => one.id === id))
            }}></textarea>
        {/if}
      {/if}

      <svg class="pointer-events-none absolute top-0 left-0 overflow-visible text-ink" width="1" height="1" aria-hidden="true">
        <polyline bind:this={ink} fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" />
      </svg>

      {#each here as one (one.person ?? one.agent)}
        {const name = $derived(authorName(app, workspace, one.person, one.agent))}
        {const color = $derived(one.agent ? (app.agent(one.agent)?.color ?? 'pink') : 'pink')}
        <!-- The colours on which white reads, in both themes: there is none of yellow. -->
        <span
          class="pointer-events-none absolute top-0 left-0 flex h-7 items-center rounded-[14px] px-2.5 text-12 font-semibold whitespace-nowrap text-white"
          style:background="var(--initial-{color === 'yellow' ? 'orange' : color})"
          style:transform="translate({one.x}px, {one.y}px)"
          role="img"
          aria-label={t.whiteboard.presence(name)}>{name}</span
        >
      {/each}
    </div>
    {#if loaded && pieces.length === 0}
      <p class="pointer-events-none absolute inset-0 flex items-center justify-center p-6 text-center text-muted">{t.whiteboard.empty}</p>
    {/if}
  </div>

  <div class="flex flex-none flex-wrap items-center gap-1">
    {#if canChange}
      <IconButton icon={more.mousePointer} label={t.whiteboard.move} size={44} look={tool === 'move' ? 'field' : 'bare'} pressed={tool === 'move'} onclick={() => (tool = 'move')} />
      <IconButton icon="pencil" label={t.whiteboard.draw} size={44} look={tool === 'draw' ? 'field' : 'bare'} pressed={tool === 'draw'} onclick={() => (tool = 'draw')} />
      <IconButton icon="plus" label={t.whiteboard.add} keys="N" size={44} onclick={() => void addNote()} />
      <IconButton icon="image" label={t.whiteboard.photo} size={44} disabled={adding.busy} onclick={() => chooser?.click()} />
      <input
        bind:this={chooser}
        type="file"
        class="hidden"
        accept="image/*"
        onchange={(event) => {
          const chosen = event.currentTarget.files?.[0]
          event.currentTarget.value = ''
          if (chosen) void addPicture(chosen)
        }}
      />
      {#if done.length > 0}<IconButton icon={more.cornerUpLeft} label={t.whiteboard.undo} keys="Control+Z" size={44} onclick={takeBack} />{/if}
      {#if undone.length > 0}<IconButton icon={more.cornerUpRight} label={t.whiteboard.redo} keys="Control+Shift+Z" size={44} onclick={again} />{/if}
      {#if selected}<IconButton icon="trash" label={t.whiteboard.erase} size={44} onclick={() => remove(selected)} />{/if}
    {/if}
    <span class="flex-1"></span>
    {#if app.participates}<Button class="h-11 px-4" onclick={() => (turning = true)}>{t.whiteboard.toThings}</Button>{/if}
  </div>
</div>

{#if turning}
  <ToThings {workspace} {file} {pieces} onclose={() => (turning = false)} />
{/if}
