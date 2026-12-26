<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte'
  import { useApp } from '../lib/app.svelte'
  import { parsePage } from '../lib/markdown'
  import { t } from '../lib/page-texts'
  import { remembered } from '../lib/storage'
  import Button from '../ui/Button.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Markdown from '../ui/Markdown.svelte'
  import { modal } from '../ui/modal'
  import { more } from '../ui/moreIcons'
  import { player } from '../voice/player.svelte'
  import { spokenLanguage } from '../voice/listen'
  import { SPOKEN_RATE } from '../voice/sound'

  type Props = {
    fileId: string
    title: string
    text: string
    /** How far down the person was, from 0 to 1. */
    place?: number
    /** Whether what is read is what the file holds, which the voice reads. */
    spoken: boolean
    /** Told how far down the person was. */
    onclose: (place: number) => void
  }
  let { fileId, title, text, place = 0, spoken, onclose }: Props = $props()

  const app = useApp()

  const WORDS_A_MINUTE = 200
  const SIZES = [1, 1.2, 1.4]
  const SIZE_KEY = 'reading-letters'
  /** The place is kept once the reader stops scrolling. */
  const SETTLED_MS = 700

  const headingId = $props.id()
  const blocks = $derived(parsePage(text))
  // A text that begins with its own title is not given a second one.
  const titled = $derived(blocks[0]?.type === 'heading')
  const minutes = $derived(Math.max(1, Math.round(text.split(/\s+/).filter(Boolean).length / WORDS_A_MINUTE)))
  const key = $derived(`file:${fileId}`)
  const sounding = $derived(player.key === key && !player.paused)

  let size = $state(Math.max(0, SIZES.indexOf(Number(remembered.read(SIZE_KEY)))))
  let page = $state<HTMLElement>()
  let at = untrack(() => place)
  let settling: ReturnType<typeof setTimeout> | undefined
  let kept = at

  const room = () => (page ? page.scrollHeight - page.clientHeight : 0)

  function keep() {
    clearTimeout(settling)
    if (Math.abs(at - kept) < 0.005) return
    kept = at
    // A place that was not kept is nothing the person has to know.
    void app.ask({ type: 'keepPlace', fileId, place: at }).catch(() => {})
  }

  function scrolled() {
    if (room() <= 0) return
    at = Math.min(1, Math.max(0, page!.scrollTop / room()))
    clearTimeout(settling)
    settling = setTimeout(keep, SETTLED_MS)
  }

  async function larger() {
    size = (size + 1) % SIZES.length
    remembered.write(SIZE_KEY, size === 0 ? undefined : String(SIZES[size]))
    const before = at
    await tick()
    if (page) page.scrollTop = before * room()
  }

  const listen = () => player.toggle(key, SPOKEN_RATE, (signal) => app.sound({ fileId, language: spokenLanguage() }, signal))

  /** Back to where the person stopped, once the text is drawn. */
  function resume(node: HTMLElement) {
    requestAnimationFrame(() => (node.scrollTop = untrack(() => place) * (node.scrollHeight - node.clientHeight)))
  }

  onDestroy(() => {
    keep()
    if (player.key === key) player.stop()
  })
</script>

<!-- The whole screen for the text alone: no menu and no panel. Escape closes it. -->
<dialog
  class="fixed inset-0 m-0 h-full max-h-none w-full max-w-none border-0 bg-panel p-0 text-ink"
  aria-labelledby={headingId}
  {@attach modal}
  oncancel={(event) => {
    event.preventDefault()
    onclose(at)
  }}
>
  <div class="flex h-full flex-col">
    <header class="mx-auto flex w-full max-w-170 flex-none items-center gap-1 px-7 pt-5 max-mid:px-4">
      <p class="min-w-0 flex-1 text-13 text-muted">{t.reader.minutes(minutes)}</p>
      <Button look="quiet" class="size-11" aria-label={t.reader.letters} title={t.reader.letters} onclick={() => void larger()}>Aa</Button>
      {#if app.voice === 'on' && spoken}
        <IconButton icon={sounding ? more.pause : more.volume} label={sounding ? t.reader.silence : t.reader.listen} size={44} onclick={listen} />
      {/if}
      <IconButton icon="x" label={t.shelf.close} size={44} onclick={() => onclose(at)} />
    </header>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (reachable by keyboard so it can be scrolled) -->
    <article bind:this={page} class="min-h-0 flex-1 overflow-y-auto" tabindex="0" onscroll={scrolled} {@attach resume} data-autofocus>
      <div class="reading mx-auto flex w-full max-w-170 flex-col gap-4 px-7 pt-4 pb-24 max-mid:px-4" style:--reading={SIZES[size]}>
        <h1 class={['text-[calc(26px*var(--letters,1)*var(--reading))] leading-tight font-semibold', titled && 'sr-only']} id={headingId}>{title}</h1>
        {#if blocks.length > 0}<Markdown {blocks} />{:else}<p class="text-muted">{t.reader.empty}</p>{/if}
      </div>
    </article>
  </div>
</dialog>

<style>
  .reading :global(.markdown) {
    gap: 16px;
    font-size: calc(17px * var(--letters, 1) * var(--reading));
    line-height: 1.65;
  }

  .reading :global(.markdown h3) {
    font-size: calc(26px * var(--letters, 1) * var(--reading));
    line-height: 1.25;
  }

  .reading :global(.markdown :is(h4, h5, h6)) {
    font-size: calc(20px * var(--letters, 1) * var(--reading));
    line-height: 1.35;
  }
</style>
