<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import type { Agent } from '../lib/protocol'

  /** `chosen` is the id of who the list shows, who may have left the team since. Absent when it is no bot. */
  type Props = { agents: Agent[]; chosen: string | undefined }
  let { agents, chosen }: Props = $props()

  const app = useApp()
  const current = $derived(chosen === undefined ? undefined : app.agent(chosen))
</script>

<!-- The bots of a list to choose from. -->
{#each choosable(agents) as one (one.id)}
  <option value={one.id}>{one.name}</option>
{/each}
{#if current?.removed}<option value={chosen}>{current.name}</option>{/if}
