<script lang="ts">
  import { offered } from '../agents/prepared/offered'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import { newAgentHref } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** A bot of its own, offered once for what the person keeps asking the main one. */
  let { conversation }: { conversation: ConversationView } = $props()

  const app = useApp()
  const answering = new Asking()
  let answered = $state<string>()

  const asked = latest(() => {
    // Asked again when something new was said.
    void conversation.messages.length
    const conversationId = conversation.id
    return () => app.ask({ type: 'botOffer', conversationId })
  })
  const offer = $derived(asked.value?.id === answered ? undefined : asked.value)

  async function answer(id: string, label: string, make: boolean) {
    if (!(await answering.run(() => app.ask({ type: 'answerBotOffer', id })))) return
    answered = id
    if (!make) return
    offered.job = label
    location.hash = newAgentHref()
  }
</script>

{#if offer}
  <section class="flex flex-col gap-3 rounded-[18px] bg-field px-3.5 py-3" aria-label={t.prepared.offer(offer.label, offer.times)}>
    <div class="flex items-center gap-3">
      <!-- Offered only where the main bot is alone, so it is the one of the talk. -->
      <Bot agent={app.agent(conversation.agentIds[0]!)} size={36} still />
      <p class="min-w-0 flex-1 [overflow-wrap:anywhere]">
        <span class="block font-semibold">{t.prepared.offer(offer.label, offer.times)}</span>
        <span class="block text-13 text-muted">{t.prepared.offerNote}</span>
      </p>
    </div>
    <div class="flex justify-end gap-2">
      <Button look="quiet" class="h-11 px-3" onclick={() => void answer(offer.id, offer.label, false)}>{t.prepared.notNow}</Button>
      <Button look="strong" class="h-11 px-4" onclick={() => void answer(offer.id, offer.label, true)}>{t.prepared.make}</Button>
    </div>
    {#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
  </section>
{/if}
