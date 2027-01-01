<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { AgentColor } from '../lib/protocol'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'

  type Props = {
    /** Drawn before the words: an icon in a tone, or what `lead` draws. */
    icon?: IconSource
    tone?: AgentColor
    lead?: Snippet
    title: string
    detail: string
    /** What happened last to it, on a line of its own. */
    last?: string
    /** Makes the whole row open something. */
    onopen?: () => void
    end: Snippet
  }
  let { icon, tone, lead, title, detail, last, onopen, end }: Props = $props()
</script>

<!-- One thing kept, on a ground of its own. -->
<!-- svelte-ignore a11y_no_static_element_interactions (with something to open it is a real button) -->
<svelte:element
  this={onopen ? 'button' : 'div'}
  class="flex min-h-15 w-full items-center gap-2 rounded-[18px] bg-field py-2 pr-1.5 pl-3 text-left"
  type={onopen ? 'button' : undefined}
  onclick={onopen}
>
  {#if icon && tone}<IconTile {icon} {tone} />{/if}
  {@render lead?.()}
  <!-- Read whole, also in a narrow column: who may use it and which site are the point of the row. -->
  <span class="flex min-w-0 flex-1 flex-col [overflow-wrap:anywhere]">
    <span class="leading-5 font-semibold">{title}</span>
    <span class="text-13 leading-[18px] text-muted">{detail}</span>
    {#if last}<span class="text-13 leading-[18px] text-muted">{last}</span>{/if}
  </span>
  {@render end()}
</svelte:element>
