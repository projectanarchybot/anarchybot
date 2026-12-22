<script lang="ts">
  import type { Agent } from '../lib/protocol'
  import AgentBadge from './AgentBadge.svelte'

  /** A short talk to show how something will look. `mine` is what the person says. */
  type Props = { agent: Pick<Agent, 'shape' | 'color'>; lines: { mine?: boolean; text: string }[] }
  let { agent, lines }: Props = $props()
</script>

<ul class="flex flex-col gap-3.5">
  {#each lines as line, index (index)}
    <li class={['flex items-end gap-2.5', line.mine && 'justify-end']}>
      {#if !line.mine}<AgentBadge {agent} size={32} />{/if}
      <p
        class={[
          'max-w-85 rounded-[22px] px-4.5 py-3 text-16 [overflow-wrap:anywhere]',
          line.mine ? 'rounded-br-lg bg-strong text-on-strong' : 'rounded-bl-lg border border-line bg-panel',
        ]}
      >
        {line.text}
      </p>
    </li>
  {/each}
</ul>
