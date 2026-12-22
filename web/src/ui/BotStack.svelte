<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import Bot from './Bot.svelte'

  type Props = { agents: Agent[]; size?: number }
  let { agents, size = 30 }: Props = $props()
</script>

<span class="stack" style:--overlap="{size * 0.18}px">
  {#each agents as agent (agent.id)}
    <Bot {agent} {size} />
  {/each}
</span>

<style>
  .stack {
    display: inline-flex;
    flex: none;
  }

  .stack :global(> * + *) {
    margin-left: calc(-1 * var(--overlap));
  }
</style>
