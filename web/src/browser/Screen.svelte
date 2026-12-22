<script lang="ts">
  import type { BrowserInput, BrowserState } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Icon from '../ui/Icon.svelte'
  import { more } from '../ui/moreIcons'
  import { isPassedAsKey, keyInput, mouseInput } from './input'

  type Props = {
    page: BrowserState
    /** Who the mark of the page is of. */
    agentName: string
    canvas?: HTMLCanvasElement
    oninput: (input: BrowserInput) => void
    /** The room there is, in which the page is then laid out. */
    onroom: (width: number, height: number) => void
  }
  let { page, agentName, canvas = $bindable(), oninput, onroom }: Props = $props()

  const keysId = $props.id()
  let width = $state(0)
  let height = $state(0)
  let keyboard = $state<HTMLTextAreaElement>()
  /** The finger on the picture, to tell how far it went. */
  let finger: { x: number; y: number } | undefined

  // The whole page, as big as fits, in the middle.
  const scale = $derived(Math.min(width / page.width, height / page.height) || 1)
  const left = $derived((width - page.width * scale) / 2)
  const top = $derived((height - page.height * scale) / 2)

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

  function dragged(event: TouchEvent) {
    const touched = event.touches[0]
    if (!page.held || !finger || !touched) return
    const { left, top } = (event.currentTarget as HTMLElement).getBoundingClientRect()
    wheel(touched.clientX - left, touched.clientY - top, finger.x - touched.clientX, finger.y - touched.clientY)
    finger = { x: touched.clientX, y: touched.clientY }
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

<div class="relative min-h-0 flex-1 overflow-hidden" bind:clientWidth={width} bind:clientHeight={height}>
  <!-- A picture until taken over; then what is done on it goes to the page. -->
  <canvas
    bind:this={canvas}
    class={['absolute', page.held ? 'cursor-default touch-none' : '']}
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
    ontouchstart={(event) => (finger = { x: event.touches[0]!.clientX, y: event.touches[0]!.clientY })}
    ontouchmove={dragged}
  ></canvas>

  <!-- Drawn over a site, not over our screen: the same in both themes. -->
  {#if page.mark}
    <div
      class="pointer-events-none absolute scheme-light rounded-xl border-2 border-orange"
      style:left="{left + page.mark.x * scale - 4}px"
      style:top="{top + page.mark.y * scale - 4}px"
      style:width="{page.mark.width * scale + 8}px"
      style:height="{page.mark.height * scale + 8}px"
      aria-hidden="true"
    >
      <span class="absolute top-full right-0 mt-1 flex items-start gap-1.5 text-orange">
        <Icon name={more.mousePointer} size={18} />
        <span class="mt-2 rounded-full bg-orange-ink px-2.5 py-0.5 text-12 font-semibold whitespace-nowrap text-panel">{agentName}</span>
      </span>
    </div>
  {/if}

  {#if page.held}
    <textarea
      bind:this={keyboard}
      class="peer absolute bottom-2 left-2 h-9 w-52 resize-none overflow-hidden rounded-full border border-outline bg-panel px-3.5 py-1.5 text-13"
      aria-label={t.browser.keyboard}
      aria-describedby={keysId}
      placeholder={t.browser.keyboard}
      autocomplete="off"
      autocapitalize="off"
      spellcheck="false"
      rows="1"
      onkeydown={(event) => key(true, event)}
      onkeyup={(event) => key(false, event)}
      oninput={written}></textarea>
    <p id={keysId} class="pointer-events-none absolute bottom-3 left-56 hidden rounded-full bg-strong px-3 py-1 text-12 text-on-strong peer-focus:block">
      {t.browser.keys}
    </p>
  {/if}
</div>
