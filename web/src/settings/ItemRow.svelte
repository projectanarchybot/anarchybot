<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    title: string
    detail: string
    /** Said of the detail when something is wrong with it. */
    wrong?: boolean
    /** A sentence that is read whole, on as many lines as it takes. */
    wrap?: boolean
    /** A title that is one of the words of the program, which is never cut. */
    wholeTitle?: boolean
    /** Opens the item, to change it. */
    onopen?: () => void
    end: Snippet
  }
  let { title, detail, wrong = false, wrap = false, wholeTitle = false, onopen, end }: Props = $props()
</script>

{#snippet words()}
  <span class={['block leading-5 font-medium', !wholeTitle && 'truncate']}>{title}</span>
  <span class={['block', wrap ? 'text-13 leading-[18px] [overflow-wrap:anywhere]' : 'truncate text-12', wrong ? 'text-red-ink' : 'text-muted']}>{detail}</span>
{/snippet}

<li class="flex min-h-12 items-center gap-2.5">
  {#if onopen}
    <button type="button" class="min-h-11 min-w-0 flex-1 rounded-lg text-left" onclick={onopen}>{@render words()}</button>
  {:else}
    <div class="min-w-0 flex-1">{@render words()}</div>
  {/if}
  {@render end()}
</li>
