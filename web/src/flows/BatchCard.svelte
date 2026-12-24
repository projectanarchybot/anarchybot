<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { usd } from '../lib/format'
  import type { Batch, BatchItem, Flow } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import Segments from '../ui/Segments.svelte'
  import { more } from '../ui/moreIcons'
  import { stepName } from './flow'

  /** A flow being done for each item of a list: how far it got and what needs a look. */
  type Props = { batch: Batch; flow?: Flow }
  let { batch, flow }: Props = $props()

  const app = useApp()
  /** More bars than these would not fit the card. */
  const MOST_BARS = 24
  const finished = $derived(batch.done + batch.passed + batch.failed)
  const going = $derived(batch.state === 'running' || batch.state === 'shown')
  const left = $derived(
    batch.state === 'running' && batch.itemMs !== undefined && finished < batch.total
      ? Math.ceil((Math.ceil((batch.total - finished) / batch.atOnce) * batch.itemMs) / 60_000)
      : undefined,
  )
  const lit = $derived.by(() => {
    const bars = Math.min(batch.total, MOST_BARS)
    return Array.from({ length: bars }, (_, bar) => bar < Math.round((finished / batch.total) * bars))
  })

  const agentAt = (item: BatchItem) => flow?.steps.find((step) => stepName(step, '') === item.step)?.agentId ?? flow?.steps.find((step) => step.agentId)?.agentId

  function about({ state, why, step }: BatchItem): { text: string; said?: string; tone: string } {
    const reason = why === 'removed' ? t.flows.rowGone : why === 'bot' ? t.flows.botGone : why
    if (state === 'on') return { text: step ?? '', said: t.flows.doing, tone: 'text-green-ink' }
    if (state === 'off') return { text: reason ?? '', said: t.flows.skipped, tone: 'text-orange-ink' }
    if (state === 'failed') return { text: reason ?? '', said: t.flows.notDone, tone: 'text-red-ink' }
    return { text: '', said: t.flows.ready, tone: 'text-blue-ink' }
  }

  // A refusal is already logged by the connection, and the list stays as it was.
  const send = (type: 'stopFlowItems' | 'goFlowItems') => void app.ask({ type, id: batch.id }).catch(() => {})
</script>

<section class="flex flex-none flex-col gap-3.5 rounded-3xl surface p-5" aria-label={batch.name}>
  <header class="flex items-center gap-2">
    <span class="flex min-w-0 flex-1 flex-col">
      <h2 class="truncate text-16 font-semibold">{batch.name}</h2>
      <span class="text-13 text-muted tabular-nums" role="status">
        {[t.flows.doneOf(finished, batch.total), left === undefined ? '' : t.flows.remaining(left), batch.state === 'stopped' ? t.flows.listStopped : batch.state === 'done' ? t.flows.listDone : '']
          .filter(Boolean)
          .join(', ')}
      </span>
    </span>
    {#if going && app.participates}<Button class="h-10 px-4" onclick={() => send('stopFlowItems')}>{t.flows.stopList}</Button>{/if}
  </header>
  <Segments {lit} />
  {#if batch.items.length > 0}
    <ul class="flex flex-col gap-3.5" aria-label={t.flows.listProgress}>
      {#each batch.items as item, at (at)}
        {const said = $derived(about(item))}
        <li>
          <svelte:element this={item.conversationId ? 'a' : 'div'} class="flex min-h-14 items-center gap-3 rounded-2xl bg-field px-3 py-1.5" href={item.conversationId ? conversationHref(item.conversationId) : undefined}>
            {#if item.state === 'off' || item.state === 'failed'}
              <Icon name={more.triangleAlert} size={34} color={item.state === 'off' ? 'orange' : 'red'} />
            {:else}
              <Bot agent={app.agent(agentAt(item) ?? '')} size={34} state={item.state === 'on' ? 'working' : 'done'} />
            {/if}
            <span class="flex min-w-0 flex-1 flex-col">
              <span class="truncate font-semibold">{item.label}</span>
              <span class="truncate text-13 text-muted">{said.text}</span>
            </span>
            <span class={['flex-none text-13 font-medium', said.tone]}>{said.said}</span>
          </svelte:element>
        </li>
      {/each}
    </ul>
  {/if}
  {#if batch.state === 'shown'}
    <p class="text-13 text-muted">
      {t.flows.firstReady}
      {#if batch.costUsd !== undefined}{t.flows.shouldCost(usd(batch.costUsd))}{/if}
    </p>
    {#if app.participates}<Button look="strong" class="h-11" onclick={() => send('goFlowItems')}>{t.flows.goOnList}</Button>{/if}
  {/if}
</section>
