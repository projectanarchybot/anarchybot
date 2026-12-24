<script lang="ts">
  import type { Snippet } from 'svelte'
  import type { Agent } from '../lib/protocol'
  import type { BotState } from '../lib/state'
  import Bot from '../ui/Bot.svelte'

  /** What a routine learned, told by the face of its bot and, below it, whatever goes with it. */
  type Props = { agent: Agent; state: BotState; title: string; note: string; label: string; children?: Snippet }
  let { agent, state, title, note, label, children }: Props = $props()
</script>

<section class="flex flex-col gap-3.5 rounded-3xl border border-line bg-card p-5" aria-label={label}>
  <header class="flex items-center gap-3">
    <Bot {agent} size={44} {state} still />
    <span class="flex min-w-0 flex-col">
      <span class="text-16 leading-[22px] font-semibold">{title}</span>
      <span class="text-13 leading-[18px] text-muted">{note}</span>
    </span>
  </header>
  {@render children?.()}
</section>
