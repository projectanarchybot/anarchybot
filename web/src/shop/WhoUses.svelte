<script lang="ts">
  import type { Agent, BotLevel } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Select from '../ui/Select.svelte'
  import { CHOICES, levelOf, type Chosen } from './levels'
  import { s } from './words'

  /** Which bots use a linked service, and how far each goes. */
  type Props = {
    bots: Agent[]
    saved: BotLevel[] | undefined
    /** What the person chose here and did not save yet. */
    chosen: Partial<Record<string, Chosen>>
    readonly: boolean
  }
  let { bots, saved, chosen = $bindable(), readonly }: Props = $props()
</script>

<section class="flex flex-col gap-2">
  <h3 class="font-semibold">{s.who}</h3>
  <ul class="flex flex-col gap-0.5">
    {#each bots as bot (bot.id)}
      <li class="flex min-h-13 items-center gap-3">
        <Bot agent={bot} size={36} state="listening" still />
        <span class="min-w-0 flex-1 truncate font-medium">{bot.name}</span>
        <Select look="chip" aria-label={s.levelOf(bot.name)} disabled={readonly} value={chosen[bot.id] ?? levelOf(saved, bot.id)} onchoose={(level) => (chosen[bot.id] = level as Chosen)}>
          {#each CHOICES as choice (choice)}<option value={choice}>{s.levels[choice]}</option>{/each}
        </Select>
      </li>
    {:else}
      <li class="text-13 text-muted">{s.noBots}</li>
    {/each}
  </ul>
</section>
