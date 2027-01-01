<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    title: string
    detail: string
    /** Said of the detail when something is wrong with it. */
    wrong?: boolean
    /** A sentence that is read whole, on as many lines as it takes. */
    wrap?: boolean
    /** Something more to read about it, under the detail. Not of one that opens. */
    link?: { label: string; act: () => void }
    /** A title that is one of the words of the program, which is never cut. */
    wholeTitle?: boolean
    /** A stronger name, as of what is looked after. */
    strong?: boolean
    /** Opens the item, to change it. */
    onopen?: () => void
    /** A drawing of what it is, before the words. */
    start?: Snippet
    end?: Snippet
    /** Across the whole width, under all of it. */
    below?: Snippet
  }
  let { title, detail, wrong = false, wrap = false, wholeTitle = false, strong = false, link, onopen, start, end, below }: Props = $props()
</script>

{#snippet words()}
  <!-- Beside a drawing there is less room, and the name is read whole. -->
  <span class={['block leading-5', strong ? 'font-semibold' : 'font-medium', !start && !wholeTitle && 'truncate']}>{title}</span>
  <span class={['block', wrap ? 'text-13 leading-[18px] [overflow-wrap:anywhere]' : 'truncate text-12', wrong ? 'text-red-ink' : 'text-muted']}>{detail}</span>
{/snippet}

<li class={['flex min-h-12 items-center gap-2.5', below && 'flex-wrap']}>
  {@render start?.()}
  {#if onopen}
    <button type="button" class="min-h-11 min-w-0 flex-1 rounded-lg text-left" onclick={onopen}>{@render words()}</button>
  {:else}
    <div class="min-w-0 flex-1">
      {@render words()}
      {#if link}<button type="button" class="block min-h-6 rounded-md text-13 leading-6 font-medium text-blue-ink" onclick={link.act}>{link.label}</button>{/if}
    </div>
  {/if}
  {@render end?.()}
  {#if below}<div class="w-full">{@render below()}</div>{/if}
</li>
