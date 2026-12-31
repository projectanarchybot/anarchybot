<!-- What the bot does in its browser, during the call. Drawn only while it is open. -->
<script lang="ts">
  import { untrack } from 'svelte'
  import { BrowserSession } from '../browser/session.svelte'
  import { useApp } from '../lib/app.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  type Props = { conversationId: string; agent: Agent; onclose: () => void }
  let { conversationId, agent, onclose }: Props = $props()

  const session = new BrowserSession(useApp())
  $effect(() => {
    const id = conversationId
    return untrack(() => session.connect(id))
  })
  const where = $derived(session.page.title ? t.call.siteAt(agent.name, session.page.title) : t.call.siteOf(agent.name))
</script>

<section class="flex w-full max-w-150 flex-col gap-3 rounded-[26px] bg-pill p-3 text-white" aria-label={t.call.siteOf(agent.name)}>
  <!-- A canvas says nothing of itself: its name is on what holds it. -->
  <div role="img" aria-label={where}>
    <canvas class="h-[170px] w-full rounded-2xl bg-white object-cover object-top mid:h-auto mid:aspect-video" bind:this={session.canvas}></canvas>
  </div>
  <div class="flex items-center gap-3">
    <Bot {agent} size={40} state="working" />
    <p class="min-w-0 flex-1 truncate font-medium">{where}</p>
    <Button look="island" class="h-11 px-4" onclick={onclose}>{t.close}</Button>
  </div>
</section>
