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

<li class="flex min-h-15 items-center gap-3 rounded-[18px] bg-field px-3.5 py-1.5">
  {@render start()}
  <span class="flex min-w-0 flex-1 flex-col wrap-anywhere">
    <span class="leading-5 font-semibold">{title}</span>
    <span class="text-13 leading-[18px] text-muted">{detail}</span>
  </span>
  {@render end?.()}
</li>
