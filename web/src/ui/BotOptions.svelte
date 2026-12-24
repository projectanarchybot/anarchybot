<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'

  /**
   * `chosen` is the id of who the list shows, who may have left the team since. Absent when it is
   * no bot, and empty while the person has not said which.
   */
  type Props = { agents: Agent[]; chosen: string | undefined }
  let { agents, chosen }: Props = $props()

  const app = useApp()
  const current = $derived(chosen ? app.agent(chosen) : undefined)
</script>

<!-- The bots of a list to choose from. -->
{#if chosen === ''}<option value="" disabled hidden>{t.chooseBot}</option>{/if}
{#each choosable(agents) as one (one.id)}
  <option value={one.id}>{one.name}</option>
{/each}
{#if current?.removed}<option value={chosen}>{current.name}</option>{/if}
