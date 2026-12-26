<script lang="ts">
  import { useApp } from '../../lib/app.svelte'
  import { latest } from '../../lib/latest.svelte'
  import { t } from '../../lib/page-texts'
  import type { FileEntry, Slide, Workspace } from '../../lib/protocol'
  import Alert from '../../ui/Alert.svelte'
  import Button from '../../ui/Button.svelte'
  import Approval from '../Approval.svelte'
  import { titleOf } from '../describe'
  import Presentation from './Presentation.svelte'
  import SlideFace from './SlideFace.svelte'

  /** `onchoose` says which slide is open, which is what is asked about. */
  type Props = { workspace: Workspace; file: FileEntry; rev: string; onchoose: (slide: string) => void }
  let { workspace, file, rev, onchoose }: Props = $props()

  const app = useApp()
  /** Whether the version that waits for a yes is the one shown. */
  let waiting = $state(false)
  let again = $state(0)
  let chosen = $state(0)
  let presenting = $state(false)

  const read = latest(() => {
    void rev
    void again
    const question = { type: 'fileSlides' as const, fileId: file.id, waiting }
    return () => app.ask(question)
  })
  const slides = $derived(read.value?.slides ?? [])
  const at = $derived(Math.min(chosen, Math.max(0, slides.length - 1)))

  $effect(() => onchoose(slides.length > 0 ? t.slides.about(at + 1) : ''))

  function choose(index: number, list: HTMLElement) {
    chosen = Math.min(slides.length - 1, Math.max(0, index))
    list.querySelectorAll('button')[chosen]?.focus()
  }

  /** The bars a small slide is drawn with: as long as what they stand for. */
  const bar = (text: string, most: number) => `${Math.max(30, Math.min(100, (text.length / most) * 100))}%`
  const bars = (slide: Slide) => slide.lines.slice(0, 2)
</script>

{#if read.value?.approval}
  <Approval
    {workspace}
    {file}
    read={read.value}
    onread={() => {
      waiting = true
      presenting = true
    }}
    onchanged={() => {
      waiting = false
      again += 1
    }}
  />
{/if}
<div class="flex min-h-0 flex-1 flex-col gap-3.5 overflow-y-auto px-5 pb-4 max-mid:px-3">
  {#if read.failure}<Alert>{read.failure}</Alert>{/if}
  {#if read.value && slides.length === 0}
    <p class="text-muted">{t.slides.empty}</p>
  {:else if slides.length > 0}
    <SlideFace slide={slides[at]!} conversationId={file.conversationId} class="w-full flex-none" />
    <div class="flex flex-none gap-2 overflow-x-auto p-0.5" role="group" aria-label={t.slides.list}>
      {#each slides as slide, index (index)}
        <button
          type="button"
          class={['flex h-14 w-22 flex-none flex-col gap-1 rounded-[10px] border-2 bg-card p-1.5', index === at ? 'border-blue' : 'border-line']}
          aria-label={t.slides.one(index + 1, slide.title)}
          aria-current={index === at}
          tabindex={index === at ? 0 : -1}
          onclick={() => (chosen = index)}
          onkeydown={(event) => {
            const by = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0
            if (by === 0) return
            event.preventDefault()
            choose(at + by, event.currentTarget.parentElement!)
          }}
        >
          <span class="block h-1.5 rounded-full bg-outline" style:width={bar(slide.title, 24)}></span>
          {#each bars(slide) as line, position (position)}<span class="block h-1 rounded-full bg-line" style:width={bar(line.text, 32)}></span>{/each}
        </button>
      {/each}
    </div>
    <div class="flex flex-none items-center gap-2">
      <Button look="strong" class="h-11 px-4" onclick={() => (presenting = true)}>{t.slides.present}</Button>
      <a class="surface flex h-11 items-center rounded-full px-4 font-medium" href="/files/{encodeURIComponent(file.id)}/pdf" aria-label={t.slides.pdf} download>{t.shelf.download}</a>
      <span class="flex-1"></span>
      <span class="text-13 text-muted tabular-nums">{t.slides.of(at + 1, slides.length)}</span>
    </div>
  {/if}
</div>

{#if presenting && slides.length > 0}
  <Presentation
    {slides}
    start={at}
    title={titleOf(file.name)}
    conversationId={file.conversationId}
    onclose={(to) => {
      chosen = to
      presenting = false
      waiting = false
    }}
  />
{/if}
