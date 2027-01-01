<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    /** The icon or the number that goes first. */
    start: Snippet
    title: string
    detail?: string
    end?: Snippet
    /** A row of the preparing of the server, with a whole column to itself. */
    tall?: boolean
    /** What is said or done under the row, with the whole width of it. */
    below?: Snippet
    /** Opens what the row is of. */
    onopen?: () => void
  }
  let { start, title, detail, end, tall = false, below, onopen }: Props = $props()
</script>

{#snippet words()}
  <span class="block leading-5 font-semibold">{title}</span>
  {#if detail}<span class="block text-13 leading-[18px] text-muted">{detail}</span>{/if}
{/snippet}

<!-- A column of Configurações is narrow: what does not leave room for the words goes under them. -->
<li class={['flex flex-wrap items-center gap-y-1 rounded-[18px] bg-field py-2.5', tall ? 'min-h-17 gap-x-3 px-4 max-mid:min-h-16 max-mid:px-3.5' : 'min-h-15 gap-x-2.5 px-3']}>
  {@render start()}
  {#if onopen}
    <button type="button" class="min-h-11 min-w-0 flex-1 basis-30 rounded-lg text-left wrap-anywhere" onclick={onopen}>{@render words()}</button>
  {:else}
    <span class="min-w-0 flex-1 basis-30 wrap-anywhere">{@render words()}</span>
  {/if}
  {#if end}<span class="ml-auto flex">{@render end()}</span>{/if}
  {#if below}<div class="flex basis-full flex-col gap-2">{@render below()}</div>{/if}
</li>
