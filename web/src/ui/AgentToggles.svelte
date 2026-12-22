<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import AgentBadge from './AgentBadge.svelte'
  import SwitchLine from './SwitchLine.svelte'

  type Props = { label: string; agentIds: string[] }
  let { label, agentIds = $bindable() }: Props = $props()

  const app = useApp()
  const agents = $derived(choosable(app.workspace?.agents ?? []))
</script>

<fieldset class="flex flex-col gap-1">
  <legend class="mb-1 font-medium">{label}</legend>
  {#each agents as agent (agent.id)}
    {#snippet lead()}<AgentBadge {agent} />{/snippet}
    <SwitchLine
      {lead}
      name={agent.name}
      help={agent.role}
      get={() => agentIds.includes(agent.id)}
      set={(on) => (agentIds = on ? [...agentIds, agent.id] : agentIds.filter((other) => other !== agent.id))}
    />
  {/each}
</fieldset>
