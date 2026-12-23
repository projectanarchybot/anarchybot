<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import BotRow from './BotRow.svelte'
  import Tick from './Tick.svelte'

  type Props = { bots: Agent[]; chosen: Record<string, boolean> }
  let { bots, chosen = $bindable() }: Props = $props()
</script>

<!-- The bots, each to be ticked. -->
{#each bots as bot (bot.id)}
  <BotRow as="label" title={bot.name} detail={bot.role}>
    {#snippet lead()}<Tick bind:checked={() => chosen[bot.id] ?? false, (value) => (chosen[bot.id] = value)} label={bot.name} />{/snippet}
    {#snippet end()}<Bot agent={bot} size={32} state="resting" still />{/snippet}
  </BotRow>
{/each}
