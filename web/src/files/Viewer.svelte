<script lang="ts">
  import { onMount } from 'svelte'
  import { t } from '../lib/page-texts'
  import type { FileEntry } from '../lib/protocol'
  import IconButton from '../ui/IconButton.svelte'
  import { modal } from '../ui/modal'
  import { more } from '../ui/moreIcons'
  import { addressOf, screenAddressOf, titleOf } from './describe'

  type Props = { pictures: FileEntry[]; start: string; title?: string; onclose: () => void }
  let { pictures, start, title, onclose }: Props = $props()

  const MOST = 8
  const THUMBS = 5
  /** How long, and how far, two touches may be apart and still be one double touch. */
  const TWICE_MS = 300
  const TWICE_PX = 32

  type Point = { x: number; y: number }

  // svelte-ignore state_referenced_locally (where it starts; from there on it is moved by the person)
  let wanted = $state(Math.max(0, pictures.findIndex((one) => one.id === start)))
  const at = $derived(Math.min(wanted, pictures.length - 1))
  const file = $derived(pictures[at]!)
  const first = $derived(Math.max(0, Math.min(at - Math.floor(THUMBS / 2), pictures.length - THUMBS)))

  /** The size of the screen is asked first; the whole picture only once it is brought near. */
  let whole = $state<string>()
  const source = $derived(whole === file.id ? addressOf(file) : screenAddressOf(file))

  let area = $state<HTMLElement>()
  let picture = $state<HTMLImageElement>()
  let view = $state.raw({ scale: 1, x: 0, y: 0 })
  /** While a finger drags, the picture follows it at once. */
  let held = $state(false)

  const pointers = new Map<number, Point>()
  /** Where one finger went down, until a second one joins it. */
  let began: (Point & { time: number }) | undefined
  let tapped: (Point & { time: number }) | undefined

  const within = (value: number, least: number, most: number) => Math.min(most, Math.max(least, value))

  /** No edge of the picture leaves the edge of the screen while it is near. */
  function place(scale: number, x: number, y: number) {
    const near = within(scale, 1, MOST)
    const reach = (size: number, room: number) => Math.max(0, (size * near - room) / 2)
    const across = reach(picture?.offsetWidth ?? 0, area?.clientWidth ?? 0)
    const down = reach(picture?.offsetHeight ?? 0, area?.clientHeight ?? 0)
    view = { scale: near, x: within(x, -across, across), y: within(y, -down, down) }
    if (near > 1) sharpen()
  }

  /** Brings near keeping `on`, counted from the middle, where it is. */
  function zoom(scale: number, on: Point = { x: 0, y: 0 }) {
    const ratio = within(scale, 1, MOST) / view.scale
    place(scale, on.x - (on.x - view.x) * ratio, on.y - (on.y - view.y) * ratio)
  }

  function sharpen() {
    const { id } = file
    if (whole === id) return
    const full = new Image()
    full.onload = () => {
      if (file.id === id) whole = id
    }
    full.src = addressOf(file)
  }

  function show(index: number) {
    wanted = within(index, 0, pictures.length - 1)
    view = { scale: 1, x: 0, y: 0 }
  }

  function pointOf({ clientX, clientY }: MouseEvent): Point {
    const box = area!.getBoundingClientRect()
    return { x: clientX - box.left - box.width / 2, y: clientY - box.top - box.height / 2 }
  }

  const apart = ([a, b]: Point[]) => Math.hypot(a!.x - b!.x, a!.y - b!.y)
  const between = ([a, b]: Point[]): Point => ({ x: (a!.x + b!.x) / 2, y: (a!.y + b!.y) / 2 })

  function down(event: PointerEvent) {
    if (event.button !== 0) return
    area!.setPointerCapture(event.pointerId)
    const point = pointOf(event)
    pointers.set(event.pointerId, point)
    held = true
    began = pointers.size === 1 ? { ...point, time: event.timeStamp } : undefined
    if (pointers.size === 2 && view.scale === 1) view = { scale: 1, x: 0, y: 0 }
  }

  function move(event: PointerEvent) {
    const last = pointers.get(event.pointerId)
    if (!last) return
    const before = [...pointers.values()]
    const point = pointOf(event)
    pointers.set(event.pointerId, point)
    const after = [...pointers.values()]
    if (after.length === 2) {
      const middle = between(after)
      zoom(view.scale * (apart(after) / (apart(before) || 1)), middle)
      place(view.scale, view.x + middle.x - between(before).x, view.y + middle.y - between(before).y)
    } else if (view.scale > 1) {
      place(view.scale, view.x + point.x - last.x, view.y + point.y - last.y)
    } else if (began) {
      view = { scale: 1, x: point.x - began.x, y: 0 }
    }
  }

  function up(event: PointerEvent) {
    if (!pointers.delete(event.pointerId) || pointers.size > 0) return
    held = false
    const from = began
    began = undefined
    if (!from) return
    const point = pointOf(event)
    const far = point.x - from.x
    if (Math.hypot(far, point.y - from.y) < 8) return tap(point, event.timeStamp)
    if (view.scale > 1) return
    const flung = Math.abs(far) > 40 && Math.abs(far) / Math.max(1, event.timeStamp - from.time) > 0.5
    if (flung || Math.abs(far) > area!.clientWidth / 4) show(at + (far < 0 ? 1 : -1))
    else view = { scale: 1, x: 0, y: 0 }
  }

  function cancel(event: PointerEvent) {
    pointers.delete(event.pointerId)
    held = pointers.size > 0
    began = undefined
    if (view.scale === 1) view = { scale: 1, x: 0, y: 0 }
  }

  function tap(point: Point, time: number) {
    const twice = tapped && time - tapped.time < TWICE_MS && Math.hypot(point.x - tapped.x, point.y - tapped.y) < TWICE_PX
    tapped = twice ? undefined : { ...point, time }
    if (twice) zoom(view.scale > 1 ? 1 : 2.5, point)
  }

  function wheel(event: WheelEvent) {
    event.preventDefault()
    zoom(view.scale * Math.exp(-event.deltaY / 400), pointOf(event))
  }

  const PANS: Record<string, Point> = { ArrowLeft: { x: 1, y: 0 }, ArrowRight: { x: -1, y: 0 }, ArrowUp: { x: 0, y: 1 }, ArrowDown: { x: 0, y: -1 } }

  /** The arrows go from picture to picture, and along the picture once it is near. */
  function key(event: KeyboardEvent) {
    const pan = PANS[event.key]
    if (event.key === '+' || event.key === '=') zoom(view.scale * 1.5)
    else if (event.key === '-') zoom(view.scale / 1.5)
    else if (event.key === '0') zoom(1)
    else if (pan && view.scale > 1) place(view.scale, view.x + pan.x * 80, view.y + pan.y * 80)
    else if (pan?.x) show(at - pan.x)
    else return
    event.preventDefault()
  }

  /** The way back of the browser and of the phone closes it, and nothing else. */
  onMount(() => history.pushState({ viewer: true }, ''))
  let leaving = false
  /** Once only, so that a second touch does not go back past the page. */
  function close() {
    if (leaving) return
    leaving = true
    history.back()
  }
</script>

<svelte:window onpopstate={onclose} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (its keys are what its buttons do) -->
<dialog
  class="fixed inset-0 m-0 flex size-full max-h-none max-w-none flex-col gap-3.5 border-0 bg-[#0b0c0e] p-4 text-white"
  aria-label={title ?? titleOf(file.name)}
  {@attach modal}
  oncancel={(event) => {
    event.preventDefault()
    close()
  }}
  onkeydown={key}
>
  <header class="flex flex-none items-center gap-2">
    <div class="min-w-0 flex-1">
      <h2 class="truncate leading-5 font-semibold">{title ?? titleOf(file.name)}</h2>
      <p class="text-13 leading-4.5 text-[#c3c8d0] tabular-nums" aria-live="polite">{t.shelf.position(at + 1, pictures.length)}</p>
    </div>
    <IconButton icon={more.download} label={t.shelf.download} size={44} href={addressOf(file)} />
    <IconButton icon="x" label={t.shelf.close} size={44} onclick={close} />
  </header>
  <!-- svelte-ignore a11y_no_static_element_interactions (the keys of the dialog and the pictures below do the same) -->
  <div
    bind:this={area}
    class="flex min-h-0 flex-1 touch-none items-center justify-center overflow-hidden select-none"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={cancel}
    onwheel={wheel}
  >
    <img
      bind:this={picture}
      class={['max-h-full max-w-full rounded-2xl', !held && 'transition-transform duration-200 ease-out']}
      style:transform="translate3d({view.x}px, {view.y}px, 0) scale({view.scale})"
      src={source}
      alt={titleOf(file.name)}
      draggable="false"
    />
  </div>
  {#if pictures.length > 1}
    <ul class="flex flex-none justify-center gap-2" aria-label={t.shelf.pictures}>
      {#each pictures.slice(first, first + THUMBS) as one, index (one.id)}
        <li class="max-w-18 min-w-0 flex-1">
          <button
            type="button"
            class={['block h-13 w-full overflow-hidden rounded-[10px]', first + index === at && 'outline-2 -outline-offset-2 outline-white']}
            aria-label={titleOf(one.name)}
            aria-current={first + index === at ? 'true' : undefined}
            onclick={() => show(first + index)}
          >
            <img class="size-full object-cover" src="{addressOf(one)}?side=256" alt="" loading="lazy" />
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</dialog>
