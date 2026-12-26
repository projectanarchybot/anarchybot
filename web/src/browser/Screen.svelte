<script lang="ts">
  import type { Agent, BrowserInput, BrowserState } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { moved, onto, pinched, placed, pointed, walked, WHOLE, type Point, type Zoom } from './gestures'
  import { isPassedAsKey, keyInput, mouseInput } from './input'

  /** How long a finger rests before it is the right button. */
  const HOLD_MS = 500

  type Props = {
    page: BrowserState
    /** Who the mark of the page is of. */
    agent: Agent
    /** A finger moves a pointer, and a tap presses where it is. */
    pointing: boolean
    /** The field that types into the page is not shown: a button beside it calls the keyboard. */
    tucked?: boolean
    /** The keyboard is up. */
    typing?: boolean
    canvas?: HTMLCanvasElement
    oninput: (input: BrowserInput) => void
    /** The room there is, in which the page is then laid out. */
    onroom: (width: number, height: number) => void
  }
  let { page, agent, pointing, tucked = false, typing = $bindable(false), canvas = $bindable(), oninput, onroom }: Props = $props()

  const keysId = $props.id()
  let width = $state(0)
  let height = $state(0)
  let keyboard = $state<HTMLTextAreaElement>()
  /** The fingers on the picture, where they last were, and what they have done so far. */
  let fingers: Point[] = []
  let first: Point = { x: 0, y: 0 }
  let went = false
  let pressed = false
  let holding: ReturnType<typeof setTimeout> | undefined
  /** How the person enlarged it, once they did. */
  let enlarged = $state.raw<Zoom>()
  let aimed = $state.raw<Point>()

  // Only who acts in the page enlarges it: who looks sees it whole. Until they do, they are taken to
  // the proof they were called for.
  const zoom = $derived(page.held ? (enlarged ?? (page.proof ? onto(page.proof, { width, height }, page) : WHOLE)) : WHOLE)
  const spot = $derived(placed(zoom, { width, height }, page))
  const scale = $derived(spot.scale)
  const left = $derived(spot.left)
  const top = $derived(spot.top)
  const pointer = $derived(aimed ?? { x: page.width / 2, y: page.height / 2 })
  /** What the agent is about to do, or is doing. */
  const doing = $derived(page.log.at(-1)?.ok === null ? page.log.at(-1) : undefined)

  export function type(): void {
    if (typing) keyboard?.blur()
    else keyboard?.focus({ preventScroll: true })
  }

  export function center(): void {
    enlarged = WHOLE
    aimed = undefined
  }

  $effect(() => {
    if (width > 0 && height > 0) onroom(width, height)
  })

  const at = (event: MouseEvent) => ({ x: event.offsetX, y: event.offsetY, scale })

  function mouse(kind: 'move' | 'down' | 'up', event: MouseEvent) {
    if (!page.held) return
    if (kind === 'down') {
      event.preventDefault()
      keyboard?.focus({ preventScroll: true })
    }
    oninput(mouseInput(kind, event, at(event)))
  }

  const wheel = (x: number, y: number, dx: number, dy: number) =>
    oninput({ type: 'mouse', kind: 'wheel', x: x / scale, y: y / scale, dx: dx / scale, dy: dy / scale })

  /** Listened to as it has to be to keep the screen from scrolling instead of the page. */
  function scrolls(node: HTMLElement) {
    const turned = (event: WheelEvent) => {
      if (!page.held) return
      event.preventDefault()
      wheel(event.offsetX, event.offsetY, event.deltaX, event.deltaY)
    }
    node.addEventListener('wheel', turned, { passive: false })
    return () => node.removeEventListener('wheel', turned)
  }

  function touching(event: TouchEvent): Point[] {
    const { left, top } = (event.currentTarget as HTMLElement).getBoundingClientRect()
    return Array.from(event.touches, ({ clientX, clientY }) => ({ x: clientX - left, y: clientY - top }))
  }

  /** A press where the finger is, or where the pointer is. */
  function press(button: 'left' | 'right') {
    const at = pointing ? pointer : { x: (first.x - left) / scale, y: (first.y - top) / scale }
    oninput({ type: 'mouse', kind: 'down', ...at, button, count: 1 })
    oninput({ type: 'mouse', kind: 'up', ...at, button, count: 1 })
  }

  function touched(event: TouchEvent) {
    if (!page.held) return
    clearTimeout(holding)
    fingers = touching(event)
    went = fingers.length > 1
    if (went) return
    first = fingers[0]!
    pressed = false
    holding = setTimeout(() => {
      pressed = true
      press('right')
    }, HOLD_MS)
  }

  function dragged(event: TouchEvent) {
    if (!page.held) return
    const now = touching(event)
    const [a, b] = fingers
    const [to, other] = now
    if (!a || !to) return
    if (b && other) enlarged = pinched(zoom, [a, b], [to, other], { width, height }, page)
    else {
      if (!went && !moved(first, to)) return
      went = true
      clearTimeout(holding)
      const [dx, dy] = [to.x - a.x, to.y - a.y]
      if (pointing) {
        aimed = pointed(pointer, dx, dy, scale, page)
        oninput({ type: 'mouse', kind: 'move', ...aimed, button: 'none' })
      } else if (zoom.by > 1) enlarged = walked(zoom, dx, dy, { width, height }, page)
      else wheel(to.x - left, to.y - top, -dx, -dy)
    }
    fingers = now
  }

  function lifted(event: TouchEvent) {
    if (!page.held) return
    clearTimeout(holding)
    fingers = touching(event)
    if (fingers.length > 0) return
    // Else the browser makes a press of its own, where the finger is.
    if (pressed || (pointing && !went)) event.preventDefault()
    if (pointing && !went && !pressed) {
      press('left')
      keyboard?.focus({ preventScroll: true })
    }
  }

  function key(down: boolean, event: KeyboardEvent) {
    // The way out, for who has only a keyboard.
    if (event.key === 'Escape' && event.shiftKey) return keyboard?.blur()
    if (!isPassedAsKey(event)) return
    event.preventDefault()
    oninput(keyInput(down, event))
  }

  function written() {
    if (!keyboard?.value) return
    oninput({ type: 'text', text: keyboard.value })
    keyboard.value = ''
  }
</script>

<!-- Kept on screen without a page too: its room is what the page will be laid out in. The fingers
     are heard around the picture: two of them rarely both fall on it. -->
<div class={['relative min-h-0 flex-1 overflow-hidden', page.held && 'touch-none']} role="presentation" bind:clientWidth={width} bind:clientHeight={height} ontouchstart={touched} ontouchmove={dragged} ontouchend={lifted} ontouchcancel={lifted}>
  <!-- A picture until taken over; then what is done on it goes to the page. -->
  <canvas
    bind:this={canvas}
    class={['absolute', page.held && 'cursor-default']}
    style:left="{left}px"
    style:top="{top}px"
    style:width="{page.width * scale}px"
    style:height="{page.height * scale}px"
    role={page.held ? 'application' : 'img'}
    aria-label={t.browser.picture(page.title || page.url)}
    {@attach scrolls}
    onmousemove={(event) => mouse('move', event)}
    onmousedown={(event) => mouse('down', event)}
    onmouseup={(event) => mouse('up', event)}
    oncontextmenu={(event) => page.held && event.preventDefault()}
  ></canvas>

  {#if page.mark}
    <div
      class="pointer-events-none absolute rounded-xl border-2 border-mark"
      style:left="{left + page.mark.x * scale - 4}px"
      style:top="{top + page.mark.y * scale - 4}px"
      style:width="{page.mark.width * scale + 8}px"
      style:height="{page.mark.height * scale + 8}px"
      aria-hidden="true"
    >
      <span class="absolute top-full right-0 mt-1 flex items-start gap-1.5 text-mark">
        <Icon name={more.mousePointer} size={18} />
        <span class="mt-2 flex items-center gap-1.5 rounded-full bg-mark-ink py-0.5 pr-2.5 pl-1 text-12 font-semibold whitespace-nowrap text-white">
          <Bot {agent} size={18} />
          {agent.name}
          {#if doing}<span class="max-w-52 truncate font-normal">{t.browser.deeds[doing.deed][0]} {doing.on}</span>{/if}
        </span>
      </span>
    </div>
  {/if}

  {#if page.held && pointing}
    <span class="pointer-events-none absolute text-ink drop-shadow-md" style:left="{left + pointer.x * scale}px" style:top="{top + pointer.y * scale}px" aria-hidden="true">
      <Icon name={more.mousePointer} size={24} />
    </span>
  {/if}

  {#if page.held}
    <textarea
      bind:this={keyboard}
      class={[
        'peer absolute bottom-2 left-2 resize-none overflow-hidden',
        tucked ? 'h-px w-px opacity-0' : 'h-9 w-52 rounded-full border border-outline bg-panel px-3.5 py-1.5 text-13',
      ]}
      aria-label={t.browser.keyboard}
      aria-describedby={keysId}
      placeholder={t.browser.keyboard}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      rows="1"
      onfocus={() => (typing = true)}
      onblur={() => (typing = false)}
      onkeydown={(event) => key(true, event)}
      onkeyup={(event) => key(false, event)}
      oninput={written}></textarea>
    <p id={keysId} class={['pointer-events-none absolute bottom-3 left-56 hidden rounded-full bg-strong px-3 py-1 text-12 text-on-strong', !tucked && 'peer-focus:block']}>
      {t.browser.keys}
    </p>
  {/if}

  {#if !page.open}
    <p class="absolute inset-0 flex items-center justify-center bg-panel p-6 text-center text-muted">{t.browser.empty(agent.name)}</p>
  {/if}
</div>
