<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    /** The icon or the number that goes first. */
    start: Snippet
    title: string
    detail: string
    end?: Snippet
    /** Opens what the row is of. */
    onopen?: () => void
  }
  let { start, title, detail, end, onopen }: Props = $props()
</script>

{#snippet words()}
  <span class="block leading-5 font-semibold">{title}</span>
  <span class="block text-13 leading-[18px] text-muted">{detail}</span>
{/snippet}

<!-- A column of Configurações is narrow: what does not leave room for the words goes under them. -->
<li class="flex min-h-15 flex-wrap items-center gap-x-2.5 gap-y-1 rounded-[18px] bg-field px-3 py-2.5">
  {@render start()}
  {#if onopen}
    <button type="button" class="min-h-11 min-w-0 flex-1 basis-30 rounded-lg text-left wrap-anywhere" onclick={onopen}>{@render words()}</button>
  {:else}
    <span class="min-w-0 flex-1 basis-30 wrap-anywhere">{@render words()}</span>
  {/if}
  {#if end}<span class="ml-auto flex">{@render end()}</span>{/if}
</li>
