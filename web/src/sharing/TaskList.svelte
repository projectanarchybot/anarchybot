<script lang="ts">
  import type { ShownTask } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { describeWhen } from '../routines/words'

  let { tasks }: { tasks: ShownTask[] } = $props()

  const events = t.automations.events as Record<string, { lead: string; word: string }>
  const saidEvent = (event: string): string => {
    const words = events[event]
    return words ? `${words.lead} ${words.word}`.trim() : t.automations.unknown(event)
  }
</script>

<ul class="flex flex-col gap-2.5 px-3.5">
  {#each tasks as task, at (at)}
    <li class="flex flex-col [overflow-wrap:anywhere]">
      <span class="font-semibold">{task.name}</span>
      <span class="text-13 text-muted">{task.when ? describeWhen(task.when) : saidEvent(task.event ?? '')}</span>
      {#each task.tasks as text, step (step)}<span class="text-13 whitespace-pre-wrap">{text}</span>{/each}
    </li>
  {/each}
</ul>
