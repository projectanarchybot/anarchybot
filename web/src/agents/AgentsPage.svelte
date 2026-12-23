<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { choosable } from '../lib/agents'
  import type { Workspace } from '../lib/protocol'
  import { agentHref, CHART_ID, newAgentHref } from '../lib/route'
  import TeamChart from '../team/TeamChart.svelte'
  import AgentForm from './AgentForm.svelte'
  import AgentList from './AgentList.svelte'
  import Made from '../live-pages/Made.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()
  const agents = $derived(choosable(workspace.agents))
  const route = $derived(app.route.page === 'agents' ? app.route : undefined)

  // With room for both, the list never stands alone.
  $effect(() => {
    if (narrow.current || !route || route.id !== undefined) return
    const first = agents[0]
    location.replace(first ? agentHref(first.id) : newAgentHref())
  })
</script>

{#if route?.id === CHART_ID}
  <TeamChart {workspace} {agents} />
{:else}
  <!-- With everything shown there is the list of them; else a bot is reached from where it talks. -->
  {#if app.advanced && (!narrow.current || route?.id === undefined)}
    <AgentList {workspace} {agents} selected={route?.id} />
  {/if}
  {#if route?.id !== undefined}
    {#key route.id}
      {#if route.made}
        <Made agentId={route.id} />
      {:else}
        <AgentForm {workspace} agentId={route.id} suggestedName={route.suggestedName} />
      {/if}
    {/key}
  {/if}
{/if}
