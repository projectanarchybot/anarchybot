<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import type { BlockBody, LivePage } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import { askBot } from './ask'

  type Props = { page: LivePage; body: Extract<BlockBody, { kind: 'alert' }> }
  let { page, body }: Props = $props()

  const app = useApp()
  const bot = $derived(app.workspace?.agents.find((one) => one.name.toLowerCase() === body.bot?.toLowerCase()) ?? app.agent(page.agentId))
</script>

<!-- Something left what is usual: who it is of, what it is and what is asked of the person. -->
<section class="flex w-full flex-wrap items-center gap-3.5 rounded-[24px] bg-orange-soft p-4">
  <Bot agent={bot} size={44} state="waiting" still />
  <div class="flex min-w-0 flex-1 basis-60 flex-col">
    <h2 class="font-semibold">{body.title}</h2>
    <p class="text-13">{body.text}</p>
  </div>
  {#if body.label && body.ask && app.participates}
    <Button look="strong" class="h-10 px-4.5" onclick={() => askBot(app, page, body.ask!)}>{body.label}</Button>
  {/if}
</section>
