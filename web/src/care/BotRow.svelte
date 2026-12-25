<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { HTMLAttributes } from 'svelte/elements'

  type Props = HTMLAttributes<HTMLElement> & {
    /** What it is in the page: a line to read, to check or to choose. */
    as?: 'div' | 'label'
    lead?: Snippet
    title: string
    detail?: string
    /** The detail is read whole, on as many lines as it takes. */
    wrap?: boolean
    end?: Snippet
  }
  let { as = 'div', lead, title, detail, wrap = false, end, class: extra, ...rest }: Props = $props()
</script>

<!-- One bot, or one choice, on a line of its own. -->
<svelte:element this={as} class={['flex min-h-15 flex-none items-center gap-3 rounded-[18px] bg-field px-3.5 py-1.5', extra]} {...rest}>
  {@render lead?.()}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="text-14 leading-5 font-semibold [overflow-wrap:anywhere]">{title}</span>
    {#if detail}<span class={['text-13 leading-[18px] text-muted', wrap ? '[overflow-wrap:anywhere]' : 'truncate']}>{detail}</span>{/if}
  </span>
  {@render end?.()}
</svelte:element>
