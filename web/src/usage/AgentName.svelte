<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import IconTile from '../ui/IconTile.svelte'

  /** Without an agent, the line of all the deleted ones. */
  type Props = { agent?: Agent; detail: string }
  let { agent, detail }: Props = $props()
</script>

<span class="flex min-w-0 items-center gap-3.5 text-left">
  {#if agent}<AgentBadge {agent} />{:else}<IconTile icon="users" tone="field" />{/if}
  <span class="flex min-w-0 flex-col">
    <span class="truncate font-semibold">{agent?.name ?? t.usagePage.removed}</span>
    {#if detail}<span class="truncate text-13 font-normal text-muted">{detail}</span>{/if}
  </span>
</span>
