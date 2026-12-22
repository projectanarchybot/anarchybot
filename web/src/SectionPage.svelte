<script lang="ts">
  import type { Snippet } from 'svelte'
  import { narrow } from './lib/app.svelte'
  import { t } from './lib/texts'
  import Tabs from './Tabs.svelte'
  import IconButton from './ui/IconButton.svelte'

  type Props = {
    title: string
    /** Said under the title where there is room. */
    note?: string
    /** Where the way back leads, on a screen that has one. */
    back?: string
    /** At the end of the line of the title. */
    aside?: Snippet
    children: Snippet
  }
  let { title, note, back, aside, children }: Props = $props()
</script>

<!-- A section of the app: its title, what scrolls under it, and on a phone the bar of sections. -->
<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class="flex flex-none items-center gap-2 px-7 py-6 max-mid:px-4 max-mid:py-3">
      {#if back}<IconButton icon="chevronLeft" label={t.back} size={44} iconSize={22} href={back} />{/if}
      <!-- A section reached from another, with the way back, has the smaller title on a phone. -->
      <div class="min-w-0 flex-1">
        <h1 class={['text-28 font-semibold', back && 'max-mid:text-22']}>{title}</h1>
        {#if note && !narrow.current}<p class="text-muted">{note}</p>{/if}
      </div>
      {@render aside?.()}
    </header>
    <div class="min-h-0 flex-1 overflow-y-auto px-7 pb-7 max-mid:px-4 max-mid:pb-2">{@render children()}</div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>
