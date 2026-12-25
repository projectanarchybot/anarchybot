<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { t } from '../lib/page-texts'
  import { smallPicture } from '../lib/picture'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'
  import { dragged, held, MOST_ZOOM, sideOf, whole, type Crop } from './crop'
  import YouActions from './YouActions.svelte'

  type Props = { source: ImageBitmap; onuse: (photo: Blob) => void; oncancel: () => void; onfail: () => void }
  let { source, onuse, oncancel, onfail }: Props = $props()

  /** What the server takes: a square this wide, of no more than so many bytes. */
  const SIDE = 256
  const MOST = 64 * 1024
  /** The circle on screen. */
  const SHOWN = 264
  const STEP = 0.05
  const NEARER = 1.15

  const size = untrack(() => ({ width: source.width, height: source.height }))
  let crop = $state.raw<Crop>(whole(size))
  let making = $state(false)

  onDestroy(() => source.close())

  /** Draws the square that shows onto a canvas, over white for what is see-through. */
  function draw(canvas: HTMLCanvasElement, { x, y, zoom }: Crop) {
    const pen = canvas.getContext('2d')
    if (!pen) return
    const side = sideOf(size, zoom)
    pen.fillStyle = '#fff'
    pen.fillRect(0, 0, canvas.width, canvas.height)
    pen.drawImage(source, x - side / 2, y - side / 2, side, side, 0, 0, canvas.width, canvas.height)
  }

  const bring = (zoom: number) => (crop = held(size, { ...crop, zoom }))

  /** The fingers on the picture: one moves it, two bring it nearer. */
  const fingers = new Map<number, { x: number; y: number }>()

  function move(event: PointerEvent) {
    const before = fingers.get(event.pointerId)
    if (!before) return
    const other = [...fingers].find(([id]) => id !== event.pointerId)?.[1]
    fingers.set(event.pointerId, { x: event.clientX, y: event.clientY })
    if (!other) {
      crop = dragged(size, crop, (event.clientX - before.x) / SHOWN, (event.clientY - before.y) / SHOWN)
      return
    }
    const apart = (at: { x: number; y: number }) => Math.hypot(at.x - other.x, at.y - other.y)
    const was = apart(before)
    if (was > 0) bring(crop.zoom * (apart({ x: event.clientX, y: event.clientY }) / was))
  }

  const MOVES: Record<string, [number, number]> = { ArrowLeft: [STEP, 0], ArrowRight: [-STEP, 0], ArrowUp: [0, STEP], ArrowDown: [0, -STEP] }

  function key(event: KeyboardEvent) {
    const by = MOVES[event.key]
    if (by) crop = dragged(size, crop, ...by)
    else if (event.key === '+' || event.key === '=') bring(crop.zoom * NEARER)
    else if (event.key === '-') bring(crop.zoom / NEARER)
    else return
    event.preventDefault()
  }

  async function use() {
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = SIDE
    draw(canvas, crop)
    making = true
    // A browser that cannot write webp makes a jpeg.
    const photo =
      (await smallPicture(canvas, SIDE, SIDE, SIDE, MOST, 'image/webp')) ?? (await smallPicture(canvas, SIDE, SIDE, SIDE, MOST))
    making = false
    if (photo) onuse(photo)
    else onfail()
  }
</script>

<div class="flex min-h-0 flex-col gap-4 overflow-y-auto px-6 pb-4 max-mid:px-5">
  <div class="flex h-75 flex-none items-center justify-center rounded-3xl bg-field">
    <button
      type="button"
      class="cursor-grab touch-none overflow-hidden rounded-full border-3 border-blue active:cursor-grabbing"
      aria-label={t.youCard.crop}
      {@attach (button) => button.focus()}
      onkeydown={key}
      onpointerdown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId)
        fingers.set(event.pointerId, { x: event.clientX, y: event.clientY })
      }}
      onpointermove={move}
      onpointerup={(event) => fingers.delete(event.pointerId)}
      onpointercancel={(event) => fingers.delete(event.pointerId)}
      onwheel={(event) => {
        event.preventDefault()
        bring(crop.zoom * (event.deltaY < 0 ? NEARER : 1 / NEARER))
      }}
    >
      <canvas class="pointer-events-none block" width={SHOWN * 2} height={SHOWN * 2} style:width="{SHOWN - 6}px" style:height="{SHOWN - 6}px" {@attach (canvas) => draw(canvas, crop)}></canvas>
    </button>
  </div>
  <div class="flex flex-none items-center gap-3">
    <IconButton icon={more.minus} label={t.youCard.farther} size={44} onclick={() => bring(crop.zoom / NEARER)} />
    <!-- Drawn by us; the control of the browser lies over it, unseen. -->
    <span class="relative h-11 min-w-0 flex-1" style:--at="{((crop.zoom - 1) / (MOST_ZOOM - 1)) * 100}%">
      <input
        class="peer absolute inset-0 z-10 size-full cursor-pointer opacity-0"
        type="range"
        min="1"
        max={MOST_ZOOM}
        step="0.01"
        aria-label={t.youCard.zoom}
        bind:value={() => crop.zoom, (zoom) => bring(zoom)}
      />
      <span class="absolute top-1/2 h-1.5 w-full -translate-y-1/2 rounded-full bg-line">
        <span class="block h-full w-(--at) rounded-full bg-blue"></span>
      </span>
      <span class="absolute top-1/2 size-6 rounded-full bg-white shadow-[0_1px_4px_#00000040] peer-focus-visible:outline-2 peer-focus-visible:outline-blue" style:left="var(--at)" style:translate="calc(var(--at) * -1) -50%"></span>
    </span>
    <IconButton icon="plus" label={t.youCard.nearer} size={44} onclick={() => bring(crop.zoom * NEARER)} />
  </div>
  <p class="text-13 text-muted">{t.youCard.drag}</p>
</div>

<YouActions label={t.youCard.use} busy={making} {oncancel} onconfirm={() => !making && void use()} />
