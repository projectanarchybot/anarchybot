<script lang="ts">
  import { t } from '../lib/page-texts'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Modal from '../ui/Modal.svelte'
  import { cut, dragged, inside, type Piece } from './crop'

  /** How far an arrow key moves or grows the piece. */
  const STEP = 8

  type Props = { onclose: () => void; onuse: (file: File) => void }
  let { onclose, onuse }: Props = $props()

  const titleId = $props.id()
  /** One picture of the screen, which leaves this device only as the piece chosen. */
  let screen = $state.raw<HTMLCanvasElement>()
  let refused = $state(false)
  let shown = $state<HTMLCanvasElement>()
  let piece = $state.raw<Piece>()
  let from: { x: number; y: number } | undefined

  /** The sharing of the screen ends with the one picture taken of it. */
  async function capture() {
    try {
      const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false })
      try {
        const video = document.createElement('video')
        video.muted = true
        video.srcObject = stream
        await video.play()
        const taken = document.createElement('canvas')
        taken.width = video.videoWidth
        taken.height = video.videoHeight
        taken.getContext('2d')?.drawImage(video, 0, 0)
        screen = taken
      } finally {
        for (const track of stream.getTracks()) track.stop()
      }
    } catch {
      refused = true
    }
  }
  void capture()

  $effect(() => {
    if (!shown || !screen) return
    shown.width = screen.width
    shown.height = screen.height
    shown.getContext('2d')?.drawImage(screen, 0, 0)
    // Its middle, to begin with: never the whole screen without it being asked for.
    const { clientWidth: width, clientHeight: height } = shown
    piece = { x: width / 4, y: height / 4, width: width / 2, height: height / 2 }
  })

  const size = () => ({ width: shown!.clientWidth, height: shown!.clientHeight })

  function at(event: PointerEvent) {
    const { left, top } = shown!.getBoundingClientRect()
    return { x: event.clientX - left, y: event.clientY - top }
  }

  function begin(event: PointerEvent) {
    from = at(event)
    ;(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId)
  }

  function drag(event: PointerEvent) {
    if (from) piece = inside(dragged(from, at(event)), size())
  }

  function key(event: KeyboardEvent) {
    const way = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[event.key]
    if (!way || !piece) return
    event.preventDefault()
    const [dx, dy] = [way[0]! * STEP, way[1]! * STEP]
    const { x, y, width, height } = piece
    piece = inside(event.shiftKey ? { x, y, width: width + dx, height: height + dy } : { x: x + dx, y: y + dy, width, height }, size())
  }

  function use() {
    if (!piece || !screen) return
    const { x, y, width, height } = cut(piece, size(), screen)
    const chosen = document.createElement('canvas')
    chosen.width = width
    chosen.height = height
    chosen.getContext('2d')?.drawImage(screen, x, y, width, height, 0, 0, width, height)
    chosen.toBlob((png) => png && onuse(new File([png], t.crop.file, { type: 'image/png' })), 'image/png')
    onclose()
  }
</script>

<Modal labelledby={titleId} width={420} {onclose}>
  <div class="flex min-h-0 flex-col gap-3 p-5">
    <h2 id={titleId} class="sr-only">{t.crop.title}</h2>
    {#if refused}<Alert>{t.crop.refused}</Alert>{/if}
    <div class={['flex min-h-37.5 justify-center overflow-hidden rounded-2xl bg-field', refused && 'hidden']}>
      <div class="relative">
        <div role="img" aria-label={t.crop.picture}>
          <canvas bind:this={shown} class="block max-h-[60vh] max-w-full"></canvas>
        </div>
        <!-- A drag chooses; the arrows move the piece, and with Shift they grow it. -->
        <div
          class="absolute inset-0 cursor-crosshair touch-none"
          role="slider"
          tabindex="0"
          aria-label={t.crop.hint}
          aria-valuenow={piece ? Math.round(piece.width) : 0}
          onpointerdown={begin}
          onpointermove={drag}
          onpointerup={() => (from = undefined)}
          onkeydown={key}
        ></div>
        {#if piece}
          <div
            class="pointer-events-none absolute rounded-[10px] border-2 border-blue"
            style:left="{piece.x}px"
            style:top="{piece.y}px"
            style:width="{piece.width}px"
            style:height="{piece.height}px"
            aria-hidden="true"
          ></div>
        {/if}
      </div>
    </div>
    <div class="flex items-center gap-1">
      <p class="min-w-0 flex-1 text-13 text-muted">{t.crop.hint}</p>
      <Button look="quiet" class="h-11 px-3" onclick={onclose}>{t.cancel}</Button>
      {#if !refused}<Button look="strong" class="h-11 px-4.5" data-autofocus disabled={!screen} onclick={use}>{t.crop.use}</Button>{/if}
    </div>
  </div>
</Modal>
