<script lang="ts">
  import { asking as askingFor } from '../conversation/describe'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import { watchAway } from '../lib/away.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import { day } from '../lib/format'
  import { t } from '../lib/page-texts'
  import { targetOf } from '../conversation/told'
  import type { Question } from '../lib/protocol'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Face from '../ui/Face.svelte'

  /** Being away, as it waits on the first screen: who asks for help, what one answers for another and the return. */
  const app = useApp()
  const answering = new Asking()
  const away = watchAway(app)
  const id = $props.id()
  const mine = $derived(away.now?.mine)
  const over = $derived(mine !== undefined && mine.until <= roughNow())

  const send = (question: Question) => void answering.run(() => app.ask(question))
</script>

{#snippet head(by: string, title: string, under: string, headingId: string)}
  {const face = $derived(app.faceOf(by))}
  <div class="flex items-center gap-3">
    <Face name={face?.name || (app.otherPerson(by) ?? t.you)} color={face?.color} src={face && app.faceAddress(face)} size={44} />
    <div class="min-w-0 flex-1">
      <h2 class="text-16 font-semibold" id={headingId}>{title}</h2>
      {#if under}<p class="text-13 text-muted">{under}</p>{/if}
    </div>
  </div>
{/snippet}

{#snippet answers(refuse: string, allow: string, refused: () => void, allowed: () => void)}
  <div class="flex gap-2">
    <Button class="h-11 flex-1 max-mid:h-12" data-safe aria-busy={answering.busy} onclick={refused}>{refuse}</Button>
    <Button look="strong" class="h-11 flex-1 max-mid:h-12" aria-busy={answering.busy} onclick={allowed}>{allow}</Button>
  </div>
{/snippet}

{#each away.now?.asking ?? [] as one (one.person)}
  <article class="flex flex-none flex-col gap-3.5 rounded-3xl surface p-4.5" aria-labelledby="{id}-asks-{one.person}">
    {@render head(one.person, t.outOfOffice.asks(app.otherPerson(one.person) ?? t.you), t.outOfOffice.asksUntil(day.format(one.until)), `${id}-asks-${one.person}`)}
    {@render answers(
      t.outOfOffice.refuse,
      t.outOfOffice.accept,
      () => send({ type: 'answerStandIn', person: one.person, accept: false }),
      () => send({ type: 'answerStandIn', person: one.person, accept: true }),
    )}
  </article>
{/each}

{#each away.now?.standing ?? [] as one (one.person)}
  <article class="flex flex-none flex-col gap-3.5 rounded-3xl surface p-4.5" aria-labelledby="{id}-stands-{one.person}">
    {@render head(one.person, t.outOfOffice.standing(app.otherPerson(one.person) ?? t.you), one.waiting.length === 0 ? t.outOfOffice.nothingWaits : '', `${id}-stands-${one.person}`)}
    {#each one.waiting as request (request.approval.id)}
      {const agent = $derived(app.agent(request.agentId))}
      <div class="flex flex-col gap-2 border-t border-line pt-3">
        <div class="flex items-center gap-2.5">
          <Bot {agent} size={32} state="waiting" />
          <p class="min-w-0 flex-1 font-medium">{agent.name}: {askingFor(request.approval)}</p>
        </div>
        <code class="max-h-32 overflow-y-auto text-13 [overflow-wrap:anywhere] whitespace-pre-wrap">{request.approval.command ?? request.approval.target}</code>
        {@render answers(
          t.outOfOffice.deny,
          t.outOfOffice.allow,
          () => send({ type: 'answerFor', approvalId: request.approval.id, allow: false }),
          () => send({ type: 'answerFor', approvalId: request.approval.id, allow: true }),
        )}
      </div>
    {/each}
  </article>
{/each}

{#if mine}
  <article class="flex flex-none flex-col gap-3 rounded-3xl surface p-4.5" aria-labelledby="{id}-mine">
    <h2 class="text-16 font-semibold" id="{id}-mine">{over ? t.outOfOffice.over : t.outOfOffice.away(day.format(mine.until))}</h2>
    {#if over}
      <ul class="flex flex-col gap-1.5">
        {#each away.now?.answered ?? [] as one (one.approval.id)}
          <li class="text-13 [overflow-wrap:anywhere]">{t.answers[one.approval.answer ?? 'expired']}: {targetOf(one.approval)}</li>
        {:else}
          <li class="text-13 text-muted">{t.outOfOffice.nothingAnswered}</li>
        {/each}
      </ul>
    {/if}
    <Button class="h-11 max-mid:h-12" aria-busy={answering.busy} onclick={() => send({ type: 'comeBack' })}>{over ? t.outOfOffice.seen : t.outOfOffice.back}</Button>
  </article>
{/if}
{#if answering.failure}<Alert>{answering.failure}</Alert>{/if}
