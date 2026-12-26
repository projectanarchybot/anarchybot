<script lang="ts">
  import { t } from '../../lib/page-texts'
  import type { Slide } from '../../lib/protocol'

  /** Kept by who presents, and changed as they go from slide to slide. */
  let { shown }: { shown: { slide: Slide; next?: Slide; at: number; total: number } } = $props()
</script>

<!-- What only who presents reads, in a window of its own. -->
<main class="flex min-h-full flex-col gap-4 bg-panel p-6 text-ink">
  <p class="text-13 text-muted">{t.slides.of(shown.at + 1, shown.total)}</p>
  <h1 class="text-22 font-semibold">{shown.slide.title || t.slides.notes}</h1>
  <div class="flex flex-col gap-3 text-18" role="region" aria-live="polite" aria-label={t.slides.notes}>
    {#each shown.slide.notes ?? [] as note, index (index)}
      <p>{note}</p>
    {:else}
      <p class="text-muted">{t.slides.noNotes}</p>
    {/each}
  </div>
  {#if shown.next?.title}<p class="mt-auto text-13 text-muted">{t.slides.next}: {shown.next.title}</p>{/if}
</main>
