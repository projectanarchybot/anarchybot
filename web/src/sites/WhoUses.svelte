<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import SwitchLine from '../ui/SwitchLine.svelte'

  let { agentIds = $bindable() }: { agentIds: string[] } = $props()

  const app = useApp()
</script>

<!-- Which bots may use something kept. -->
<fieldset>
  <legend class="mb-0.5 font-medium">{t.sites.who}</legend>
  {#each choosable(app.workspace?.agents ?? []) as agent (agent.id)}
    <SwitchLine
      name={agent.name}
      get={() => agentIds.includes(agent.id)}
      set={(on) => (agentIds = on ? [...agentIds, agent.id] : agentIds.filter((id) => id !== agent.id))}
    >
      {#snippet lead()}<Bot {agent} size={36} />{/snippet}
    </SwitchLine>
  {/each}
</fieldset>
