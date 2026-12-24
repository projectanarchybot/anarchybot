<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { timeOfDay } from '../lib/format'
  import { roughNow } from '../lib/clock.svelte'
  import { dayOf } from '../lib/page-format'
  import { t } from '../lib/page-texts'
  import type { HelpOffer, StoppedApp } from '../lib/protocol'
  import { AGENDA, EMAIL, newId } from '../lib/route'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'

  /** What the main bot offers: one thing, one button, or a linked app to sign in again. */
  type Props = { help?: HelpOffer; stopped?: StoppedApp; main: string; onanswered: () => void }
  let { help, stopped, main, onanswered }: Props = $props()

  const app = useApp()
  const answering = new Asking()

  const card = $derived.by(() => {
    if (stopped) {
      return {
        agentId: main,
        id: stopped.key,
        title: stopped.app === 'mail' ? t.offering.stoppedMail : t.offering.stoppedCalendar,
        detail: t.offering.stoppedText(dayOf(stopped.at, roughNow()), timeOfDay(stopped.at)),
        button: t.offering.again,
      }
    }
    return help && { agentId: help.agentId, id: help.id, title: help.title, detail: help.detail, button: help.button }
  })

  const answer = async (id: string, yes: boolean) => {
    await answering.run(() => app.ask({ type: 'answerOffer', id, yes }))
    if (!answering.failure) onanswered()
  }

  function take(id: string, agentId: string) {
    if (stopped) {
      location.hash = stopped.app === 'mail' ? EMAIL : AGENDA
      return
    }
    // What is asked is what was read, so that nothing hidden is ever asked in the person's name.
    const text = `${help?.button}: ${help?.title}. ${help?.detail}`
    const written = { conversationId: newId(), messageId: newId(), text }
    if (app.startConversation([agentId], { written })) void answer(id, true)
  }
</script>

{#if card}
  <article class="flex flex-none flex-col gap-3.5 rounded-3xl surface p-4.5" aria-label={card.title}>
    <div class="flex items-start gap-3">
      <Bot agent={app.agent(card.agentId)} size={44} state="listening" />
      <div class="min-w-0 flex-1">
        <h2 class="text-16 leading-[22px] font-semibold">{card.title}</h2>
        <p class="text-13 leading-[19px] text-muted">{card.detail}</p>
      </div>
    </div>
    {#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
    <div class="flex gap-1.5">
      {#if app.participates}
        <Button look="strong" class="h-11 px-4.5" aria-busy={answering.busy} onclick={() => take(card.id, card.agentId)}>{card.button}</Button>
        <Button look="quiet" class="h-11 px-4.5" aria-busy={answering.busy} onclick={() => void answer(card.id, false)}>{t.offering.no}</Button>
      {/if}
    </div>
  </article>
{/if}
