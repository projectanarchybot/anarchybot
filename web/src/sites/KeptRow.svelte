<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { AgentColor } from '../lib/protocol'
  import IconTile from '../ui/IconTile.svelte'
  import type { IconSource } from '../ui/icons'

  type Props = {
    icon: IconSource
    tone: AgentColor
    title: string
    detail: string
    /** Makes the whole row open something. */
    onopen?: () => void
    end: Snippet
  }
  let { icon, tone, title, detail, onopen, end }: Props = $props()
</script>

<!-- One thing kept, on a ground of its own. -->
<!-- svelte-ignore a11y_no_static_element_interactions (with something to open it is a real button) -->
<svelte:element
  this={onopen ? 'button' : 'div'}
  class="flex min-h-15 w-full items-center gap-3 rounded-[18px] bg-field px-3.5 text-left"
  type={onopen ? 'button' : undefined}
  onclick={onopen}
>
  <IconTile {icon} {tone} />
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate leading-5 font-semibold">{title}</span>
    <span class="truncate text-13 leading-[18px] text-muted">{detail}</span>
  </span>
  {@render end()}
</svelte:element>
