<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import AgentBadge from './AgentBadge.svelte'

  type Props = { agents: Agent[]; size?: number }
  let { agents, size = 30 }: Props = $props()
</script>

<span class="stack" style:--radius="{size * 0.32}px">
  {#each agents as agent (agent.id)}
    <span class="one"><AgentBadge {agent} {size} /></span>
  {/each}
</span>

<style>
  .stack {
    display: inline-flex;
    flex: none;
  }

  .one {
    display: inline-flex;
    border-radius: var(--radius);
    box-shadow: 0 0 0 2px var(--panel);
  }

  .one + .one {
    margin-left: -6px;
  }
</style>
