<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    /** The icon or the number that goes first. */
    start: Snippet
    title: string
    detail: string
    end?: Snippet
  }
  let { start, title, detail, end }: Props = $props()
</script>

<!-- A column of Configurações is narrow: what does not leave room for the words goes under them. -->
<li class="flex min-h-15 flex-wrap items-center gap-x-2.5 gap-y-1 rounded-[18px] bg-field px-3 py-1.5">
  {@render start()}
  <span class="flex min-w-0 flex-1 basis-30 flex-col wrap-anywhere">
    <span class="leading-5 font-semibold">{title}</span>
    <span class="text-13 leading-[18px] text-muted">{detail}</span>
  </span>
  {#if end}<span class="ml-auto flex">{@render end()}</span>{/if}
</li>
