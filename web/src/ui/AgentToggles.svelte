<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import Bot from './Bot.svelte'
  import SwitchLine from './SwitchLine.svelte'

  /** `except` is left out of those to choose, and no more than `most` are chosen. */
  type Props = { label: string; agentIds: string[]; except?: string; most?: number }
  let { label, agentIds = $bindable(), except, most = Infinity }: Props = $props()

  const app = useApp()
  const agents = $derived(choosable(app.workspace?.agents ?? []).filter((agent) => agent.id !== except))
</script>

<fieldset class="flex flex-col gap-1">
  <legend class="mb-1 font-medium">{label}</legend>
  {#each agents as agent (agent.id)}
    {#snippet lead()}<Bot {agent} />{/snippet}
    <SwitchLine
      {lead}
      name={agent.name}
      help={agent.role}
      disabled={!agentIds.includes(agent.id) && agentIds.length >= most}
      get={() => agentIds.includes(agent.id)}
      set={(on) => (agentIds = on ? [...agentIds, agent.id] : agentIds.filter((other) => other !== agent.id))}
    />
  {/each}
</fieldset>
