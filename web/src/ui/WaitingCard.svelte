<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Agent } from '../lib/protocol'
  import Bot from './Bot.svelte'

  /** `first` is the one that has waited the longest, drawn to be answered before the others. */
  type Props = { agent: Agent; title: string; first: boolean; lines: Snippet; children: Snippet }
  let { agent, title, first, lines, children }: Props = $props()

  const id = $props.id()
</script>

<!-- What waits for the person, answered where it is. -->
<article class={['card', first && 'first']} aria-labelledby={id}>
  <div class="flex items-center gap-3">
    <Bot {agent} size={44} state="waiting" />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" {id}>{title}</h2>
      {@render lines()}
    </div>
  </div>
  {@render children()}
</article>

<style>
  .card {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: 14px;
    padding: 18px;
    border: 1px solid var(--line);
    border-radius: 24px;
    background: var(--panel);
  }

  .first {
    border: 1.5px solid var(--orange);
    box-shadow: 0 10px 28px #f060101f;
  }

  @media (width < 820px) {
    .card {
      gap: 12px;
      padding: 16px;
      border-radius: 22px;
    }
  }
</style>
