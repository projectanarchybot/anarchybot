<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import { t } from '../lib/page-texts'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  type Props = { agentIds: string[] }
  let { agentIds = $bindable() }: Props = $props()

  const app = useApp()
  const agents = $derived(choosable(app.workspace?.agents ?? []))
</script>

<fieldset class="flex flex-col gap-1">
  <legend class="mb-1 font-medium">{t.skills.usedBy}</legend>
  {#each agents as agent (agent.id)}
    {#snippet lead()}<AgentBadge {agent} />{/snippet}
    <SwitchLine
      {lead}
      name={agent.name}
      help={agent.role}
      checked={agentIds.includes(agent.id)}
      onchange={(on) => (agentIds = on ? [...agentIds, agent.id] : agentIds.filter((other) => other !== agent.id))}
    />
  {/each}
</fieldset>
