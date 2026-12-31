<script lang="ts">
  import { mount, onDestroy, unmount } from 'svelte'
  import { t } from '../../lib/page-texts'
  import type { Slide } from '../../lib/protocol'
  import IconButton from '../../ui/IconButton.svelte'
  import { modal } from '../../ui/modal'
  import { more } from '../../ui/moreIcons'
  import Notes from './Notes.svelte'
  import SlideFace from './SlideFace.svelte'
  import { turned } from './turns'

  type Props = { slides: Slide[]; start: number; title: string; conversationId?: string; onclose: (at: number) => void }
  let { slides, start, title, conversationId, onclose }: Props = $props()

  /** How far a finger goes across to turn the page. */
  const SWIPE_PX = 50

  const headingId = $props.id()
  // svelte-ignore state_referenced_locally (where it starts; from there on the person turns)
  let wanted = $state(start)
  const at = $derived(Math.min(wanted, slides.length - 1))
  const told = $derived({ slide: slides[at]!, next: slides[at + 1], at, total: slides.length })

  /** The other window, when there is one, and what it was last shown. */
  let notes: { window: Window; shown: { slide: Slide; next?: Slide; at: number; total: number }; drawn: object } | undefined
  let blocked = $state(false)

  $effect(() => {
    const now = told
    if (notes) Object.assign(notes.shown, now)
  })

  const go = (to: number) => (wanted = Math.min(slides.length - 1, Math.max(0, to)))
  const close = () => onclose(at)

  function pressed(event: KeyboardEvent) {
    if (event.key.toLowerCase() === 'n') openNotes()
    else {
      const to = turned(event.key, at, slides.length)
      if (to === undefined) return
      go(to)
    }
    event.preventDefault()
  }

  /** A window of the same page with nothing but the notes, drawn from here. */
  function openNotes() {
    if (notes && !notes.window.closed) return notes.window.focus()
    closeNotes()
    const other = window.open('', 'slide-notes', 'popup,width=480,height=640')
    blocked = !other
    if (!other) return
    other.document.title = `${t.slides.notes}: ${title}`
    other.document.head.replaceChildren(...[...document.querySelectorAll('link[rel="stylesheet"], style')].map((one) => one.cloneNode(true)))
    Object.assign(other.document.documentElement.dataset, document.documentElement.dataset)
    other.document.documentElement.lang = document.documentElement.lang
    other.document.body.replaceChildren()
    const shown = $state({ ...told })
    notes = { window: other, shown, drawn: mount(Notes, { target: other.document.body, props: { shown } }) }
    other.addEventListener('keydown', pressed)
  }

  function closeNotes() {
    if (!notes) return
    void unmount(notes.drawn)
    notes.window.close()
    notes = undefined
  }

  onDestroy(closeNotes)

  let from: number | undefined
</script>

<!-- The slides alone on the whole screen, turned by the keys, by a touch or by a finger across. -->
<dialog
  class="always-dark fixed inset-0 m-0 h-full max-h-none w-full max-w-none border-0 bg-black p-0 text-ink"
  aria-labelledby={headingId}
  {@attach modal}
  onkeydown={pressed}
  oncancel={(event) => {
    event.preventDefault()
    close()
  }}
>
  <div class="flex h-full flex-col items-center justify-center gap-2 p-3">
    <h1 class="sr-only" id={headingId}>{title}</h1>
    <!-- The button lies over the slide instead of holding it: its name is what it does, and the line below reads the slide. -->
    <div class="relative flex min-h-0 w-full flex-1 items-center justify-center [container-type:size]">
      <div class="contents" aria-hidden="true">
        <SlideFace slide={slides[at]!} {conversationId} class="w-[min(100cqw,177.7cqh)]" />
      </div>
      <button
        type="button"
        class="absolute inset-0 touch-pan-y"
        aria-label={t.slides.next}
        data-autofocus
        onpointerdown={(event) => (from = event.clientX)}
        onclick={(event) => {
          const across = from === undefined || event.detail === 0 ? 0 : event.clientX - from
          go(at + (across > SWIPE_PX ? -1 : 1))
        }}
      ></button>
    </div>
    <p class="sr-only" role="status">{t.slides.one(at + 1, slides[at]!.title)}. {slides[at]!.lines.map((line) => line.text).join('. ')}</p>
    <div class="flex flex-none items-center gap-1">
      <IconButton icon="chevronLeft" label={t.slides.previous} size={44} disabled={at === 0} onclick={() => go(at - 1)} />
      <span class="min-w-16 text-center text-13 text-muted tabular-nums">{t.slides.of(at + 1, slides.length)}</span>
      <IconButton icon={more.chevronRight} label={t.slides.next} size={44} disabled={at === slides.length - 1} onclick={() => go(at + 1)} />
      <IconButton icon={more.externalLink} label={t.slides.openNotes} keys="N" size={44} onclick={openNotes} />
      <IconButton icon="x" label={t.slides.end} size={44} onclick={close} />
    </div>
    {#if blocked}<p class="text-13 text-orange-ink" role="alert">{t.slides.blocked}</p>{/if}
  </div>
</dialog>
