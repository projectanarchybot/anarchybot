<script lang="ts">
  import { choosable } from '../lib/agents'
  import { useApp } from '../lib/app.svelte'
  import { Asking } from '../lib/asking.svelte'
  import type { ConversationView, MessageView } from '../lib/conversation.svelte'
  import { latest } from '../lib/latest.svelte'
  import { t } from '../lib/page-texts'
  import type { Agent, SplitRow } from '../lib/protocol'
  import { conversationHref } from '../lib/route'
  import PickDialog from '../board/PickDialog.svelte'
  import Alert from '../ui/Alert.svelte'
  import Bot from '../ui/Bot.svelte'
  import Button from '../ui/Button.svelte'
  import TextDialog from '../ui/TextDialog.svelte'
  import { asking as askingOf, doing } from './describe'

  /** One row for each thing a message asked for. Each is a task of the board, on its own. */
  type Props = { conversation: ConversationView; message: MessageView }
  let { conversation, message }: Props = $props()

  const app = useApp()
  const acting = new Asking()
  // Asked again whenever a task changes, which is what a row is.
  const found = latest(() => {
    void app.workspace?.itemsRev
    const question = { type: 'splitRows', conversationId: conversation.id, messageId: message.id } as const
    return () => app.ask(question)
  })
  const rows = $derived(found.value ?? [])
  const done = $derived(rows.filter((row) => row.stage === 'done').length)

  let opened = $state<string>()
  let answering = $state.raw<SplitRow>()
  let giving = $state.raw<SplitRow>()

  type State = 'done' | 'doing' | 'asks' | 'stopped'

  const requestOf = (row: SplitRow) => app.workspace?.requests.find((one) => one.conversationId === row.conversationId)

  function stateOf(row: SplitRow): State {
    if (row.stage === 'done') return 'done'
    if (row.asks !== undefined || (row.stage === 'waiting' && requestOf(row))) return 'asks'
    return row.stage === 'todo' ? 'stopped' : 'doing'
  }

  function subOf(row: SplitRow): string | undefined {
    const state = stateOf(row)
    if (state === 'done') return row.said
    if (state === 'asks') return row.asks ?? askingOf(requestOf(row)!.approval)
    if (state === 'stopped') return row.reason === undefined || row.reason === 'stopped' ? t.rows.stopped : t.rows.failed
    const activity = app.workspace?.live.find(
      (one) => one.conversationId === row.conversationId && one.activity.agentId === row.agentId,
    )?.activity
    return activity?.state === 'working' && activity.step ? doing(activity.step) : undefined
  }

  const faces = { done: 'done', doing: 'working', asks: 'waiting', stopped: 'resting' } as const

  function respond(row: SplitRow) {
    if (row.asks !== undefined) answering = row
    else location.hash = conversationHref(row.conversationId!)
  }

  function answer(row: SplitRow, text: string) {
    answering = undefined
    // A row that already began is answered in its own conversation.
    if (row.conversationId) app.say(row.conversationId, text)
    else void acting.run(() => app.ask({ type: 'answerRow', id: row.id, text }))
  }

  const stop = (row: SplitRow) => void acting.run(() => app.ask({ type: 'moveItem', id: row.id, stage: 'todo' }))
  const start = (row: SplitRow) => void acting.run(() => app.ask({ type: 'startItem', id: row.id }))

  function give(row: SplitRow, bot: Agent | undefined) {
    giving = undefined
    void acting.run(async () => {
      const began = row.conversationId !== undefined
      if (row.stage === 'doing' || row.stage === 'waiting') await app.ask({ type: 'moveItem', id: row.id, stage: 'todo' })
      await app.ask({ type: 'saveItem', item: { id: row.id, agent: bot?.name ?? 'none' } })
      if (bot && began) await app.ask({ type: 'startItem', id: row.id })
    })
  }
</script>

{#snippet face(row: SplitRow)}
  {#if row.agentId}
    <Bot agent={app.agent(row.agentId)} size={36} state={faces[stateOf(row)]} />
  {/if}
{/snippet}

{#if found.failure}<Alert>{found.failure}</Alert>{/if}
{#if rows.length > 0}
  <div class="flex max-w-105 flex-col">
    <ul class="flex flex-col divide-y divide-line" aria-label={t.rows.label}>
      {#each rows as row (row.id)}
        {const state = $derived(stateOf(row))}
        {const sub = $derived(subOf(row))}
        <li class="flex flex-col gap-2 py-2.5">
          <div class="flex items-center gap-3">
            <button
              type="button"
              class="flex min-h-11 min-w-0 flex-1 items-center gap-3 text-left"
              aria-expanded={state === 'done' || !app.participates ? undefined : opened === row.id}
              onclick={() => {
                if (state === 'done' || !app.participates) {
                  if (row.conversationId) location.hash = conversationHref(row.conversationId)
                } else opened = opened === row.id ? undefined : row.id
              }}
            >
              {@render face(row)}
              <span class="min-w-0 flex-1">
                <span class="block truncate text-14 font-semibold">{row.title}</span>
                {#if sub}<span class="block truncate text-13 text-muted">{sub}</span>{/if}
              </span>
            </button>
            {#if state === 'done'}
              <span class="flex h-6 flex-none items-center rounded-full bg-green-soft px-2.5 text-12 font-semibold text-green-ink">{t.rows.done}</span>
            {:else if state === 'doing'}
              <span class="flex h-6 flex-none items-center rounded-full bg-blue-soft px-2.5 text-12 font-semibold text-blue-ink">{t.rows.doing}</span>
            {:else if state === 'asks' && app.participates}
              <Button look="strong" class="h-11 px-4" onclick={() => respond(row)}>{t.rows.answer}</Button>
            {/if}
          </div>
          {#if opened === row.id && state !== 'done'}
            <div class="flex flex-wrap gap-2">
              {#if row.conversationId && row.stage !== 'todo'}
                <Button class="h-11 px-4" inert={acting.busy} onclick={() => stop(row)}>{t.rows.stop}</Button>
              {:else if state === 'stopped'}
                <Button class="h-11 px-4" inert={acting.busy} onclick={() => start(row)}>{t.rows.retry}</Button>
              {/if}
              <Button class="h-11 px-4" inert={acting.busy} onclick={() => (giving = row)}>{t.rows.give}</Button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
    <p class="pt-2 text-13 text-muted">{t.rows.count(done, rows.length)}</p>
    {#if acting.failure}<Alert>{acting.failure}</Alert>{/if}
  </div>
{/if}

{#if answering}
  {const row = $derived(answering!)}
  <TextDialog title={row.title} label={row.asks ?? row.title} text="" submitLabel={t.rows.answer} onclose={() => (answering = undefined)} onsave={(text) => answer(row, text)}>
    <p class="text-14 text-muted [overflow-wrap:anywhere]">{row.asks}</p>
  </TextDialog>
{/if}

{#if giving}
  <PickDialog
    bots={choosable(app.workspace?.agents ?? []).filter((one) => one.id !== giving!.agentId)}
    submitLabel={t.rows.give}
    onclose={() => (giving = undefined)}
    onpick={(bot) => give(giving!, bot)}
  />
{/if}
