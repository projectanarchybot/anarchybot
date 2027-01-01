<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent } from '../lib/protocol'
  import { newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** A bot that is not in the group is named: it can be asked this once, or put in the group. */
  type Props = { conversation: ConversationView; agent: Agent; onjoin: () => void; onasked: () => void }
  let { conversation, agent, onjoin, onasked }: Props = $props()

  const app = useApp()
  const asking = new Asking()

  async function ask() {
    const message = { id: newId(), text: conversation.draft.trim() }
    const sent = await asking.run(() =>
      app.ask({ type: 'askOnce', conversationId: conversation.id, agentId: agent.id, message }),
    )
    // What was written stays when it could not go.
    if (sent) onasked()
  }
</script>

<section class="mb-2 flex flex-col gap-3 rounded-[22px] bg-card p-4 ring-1 ring-line ring-inset" aria-label={agent.name}>
  <header class="flex items-center gap-3">
    <Bot {agent} size={40} />
    <div class="min-w-0 flex-1">
      <h3 class="truncate text-14 font-semibold">{agent.name}</h3>
      <p class="text-13 text-muted">{t.once.outside}</p>
    </div>
  </header>
  <div class="flex flex-wrap gap-2">
    <Button look="strong" class="h-11 px-4" inert={asking.busy} onclick={() => void ask()}>{t.once.ask}</Button>
    <Button class="h-11 px-4" inert={asking.busy} onclick={onjoin}>{t.once.join}</Button>
  </div>
  <p class="text-13 text-muted">{t.once.note}</p>
  {#if asking.failure}<Alert>{asking.failure}</Alert>{/if}
</section>
