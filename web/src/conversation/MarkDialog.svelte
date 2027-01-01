<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Attachment } from '../lib/protocol'
  import Button from '../ui/Button.svelte'
  import Dialog from '../ui/Dialog.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { around, moved, type Mark } from './marks'

  /** Comments at points of a photo, which go as one message with a small cut of each point. */
  let { conversation, photo, onclose }: { conversation: ConversationView; photo: Attachment; onclose: () => void } = $props()

  const app = useApp()
  const MOST = 9
  const CUT = 320
  const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }

  let picture = $state<HTMLImageElement>()
  let marks = $state<Mark[]>([])
  let sending = $state(false)
  const said = $derived(marks.filter((mark) => mark.said.trim() !== ''))

  function add(x: number, y: number) {
    if (marks.length < MOST) marks.push({ x, y, said: '' })
  }

  function touch(event: MouseEvent) {
    const box = picture!.getBoundingClientRect()
    add(((event.clientX - box.left) / box.width) * 100, ((event.clientY - box.top) / box.height) * 100)
  }

  /** The arrows move a point, farther with Shift. */
  function key(event: KeyboardEvent, at: number) {
    const step = ARROWS[event.key]
    if (!step) return
    event.preventDefault()
    const far = event.shiftKey ? 10 : 1
    marks[at] = moved(marks[at]!, step[0] * far, step[1] * far)
  }

  async function cut(mark: Mark, number: number): Promise<File> {
    const piece = around(mark, picture!.naturalWidth, picture!.naturalHeight)
    const canvas = document.createElement('canvas')
    canvas.width = canvas.height = Math.min(CUT, piece.width)
    canvas.getContext('2d')!.drawImage(picture!, piece.x, piece.y, piece.width, piece.height, 0, 0, canvas.width, canvas.height)
    const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/jpeg', 0.85))
    return new File([blob!], t.marks.cut(number), { type: 'image/jpeg' })
  }

  async function send() {
    if (sending || said.length === 0) return
    sending = true
    const lines = said.map((mark, at) => t.marks.line(at + 1, Math.round(mark.x), Math.round(mark.y), mark.said.trim()))
    const cuts = await Promise.all(said.map((mark, at) => cut(mark, at + 1)))
    app.attach(conversation, cuts)
    app.send(conversation, [t.marks.about(photo.name), ...lines].join('\n'))
    onclose()
  }
</script>

<Dialog title={t.marks.title} submitLabel={t.marks.send(said.length)} busy={sending} {onclose} onsubmit={() => void send()}>
  <div class="flex flex-col gap-3">
    <p class="text-13 text-muted">{t.marks.how}</p>
    <div class="relative self-center">
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions (the button below puts a point by keyboard) -->
      <img bind:this={picture} class="block max-h-80 max-w-full cursor-crosshair rounded-2xl" src="/files/{photo.id}" alt={photo.name} onclick={touch} />
      {#each marks as mark, at (at)}
        <button
          type="button"
          class="absolute flex size-8 -translate-1/2 items-center justify-center rounded-full border-2 border-white bg-blue text-14 font-semibold text-white"
          style:left="{mark.x}%"
          style:top="{mark.y}%"
          aria-label={t.marks.point(at + 1, Math.round(mark.x), Math.round(mark.y))}
          onkeydown={(event) => key(event, at)}
        >
          {at + 1}
        </button>
      {/each}
    </div>
    <ol class="flex flex-col gap-2">
      {#each marks as mark, at (at)}
        <li class="flex items-center gap-2">
          <span class="w-5 flex-none text-center font-semibold tabular-nums" aria-hidden="true">{at + 1}</span>
          <input class="control min-w-0 flex-1 max-mid:text-16" aria-label={t.marks.comment(at + 1)} maxlength="300" bind:value={mark.said} />
          <IconButton icon="x" label={t.marks.remove(at + 1)} size={44} iconSize={16} onclick={() => marks.splice(at, 1)} />
        </li>
      {/each}
    </ol>
    {#if marks.length < MOST}<Button class="h-11 self-start px-4" onclick={() => add(50, 50)}>{t.marks.add}</Button>{/if}
  </div>
</Dialog>
