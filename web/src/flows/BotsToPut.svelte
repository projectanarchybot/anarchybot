<script lang="ts">
  import { choosable } from '../lib/agents'
  import type { Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import You from '../ui/You.svelte'
  import { carryBot } from './drag'

  /** Each one puts a step of theirs on the path, when pressed or dragged to it. */
  type Props = { workspace: Workspace; full: boolean; onput: (agentId: string | undefined) => void }
  let { workspace, full, onput }: Props = $props()
</script>

<section class="flex flex-col gap-1.5" aria-labelledby="put">
  <h2 class="text-16 font-semibold" id="put">{t.flows.putOnPath}</h2>
  <ul class="flex flex-wrap gap-2">
    {#each choosable(workspace.agents) as bot (bot.id)}
      <li class="flex">
        <button type="button" class="finger rounded-xl" aria-label={t.flows.put(bot.name)} disabled={full} draggable="true" ondragstart={(event) => carryBot(event, bot.id)} onclick={() => onput(bot.id)}>
          <Bot agent={bot} size={36} state="listening" still />
        </button>
      </li>
    {/each}
    <li class="flex">
      <button type="button" class="finger rounded-full" aria-label={t.flows.put(t.you)} disabled={full} onclick={() => onput(undefined)}>
        <You size={36} class="text-12" />
      </button>
    </li>
  </ul>
</section>
