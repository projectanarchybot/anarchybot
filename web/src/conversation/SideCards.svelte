<script lang="ts">
  import { stripOf } from '../flows/flow'
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { since } from '../lib/format'
  import MissionCard from '../care/MissionCard.svelte'
  import type { AnsweredRequest } from '../lib/protocol'
  import { agentHref } from '../lib/route'
  import { STATE_TINTS, type BotState } from '../lib/state'
  import { t } from '../lib/page-texts'
  import { targetOf } from './told'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import { more } from '../ui/moreIcons'
  import StopHere from './StopHere.svelte'
  import AttachmentList from './AttachmentList.svelte'
  import AttachmentsCard from './AttachmentsCard.svelte'
  import ChangesCard from './ChangesCard.svelte'
  import { lineOf } from './describe'

  /** Who is in the conversation, what came out of it and what happened in it. */
  type Props = {
    conversation: ConversationView
    totals: { added: number; removed: number }
    oncall: () => void
    onreview: () => void
    onadd?: () => void
    onremove: (id: string) => void
  }
  let { conversation, totals, oncall, onreview, onadd, onremove }: Props = $props()

  const app = useApp()
  /** The latest things that happened, enough to know where it stands. */
  const SHOWN = 5

  let answered = $state.raw<AnsweredRequest[]>([])
  const pending = $derived((app.workspace?.requests ?? []).map((one) => one.approval.id).join())

  // What was answered grows whenever something stops waiting, here or in another tab.
  $effect(() => {
    void pending
    app.ask({ type: 'answered' }).then(
      (latest) => (answered = latest),
      () => {},
    )
  })

  const agents = $derived(app.agentsOf(conversation.agentIds))
  // Who sees all of it has the changes and the attachments in cards of their own.
  const files = $derived(app.advanced ? [] : (conversation.changes?.files ?? []))
  const attached = $derived(app.advanced ? [] : conversation.attachments)
  const run = $derived(app.workspace?.runs?.find((one) => one.conversationId === conversation.id && one.state === 'running'))
  const parts = $derived(run ? stripOf(run, (id) => app.agent(id), t.strip) : [])

  /** What it does, when it joins, or its role while it has nothing to do with this. */
  function about(agentId: string, state: BotState, role: string): string {
    if (conversation.group?.stopped.includes(agentId)) return t.inGroup.stopped
    const joins = parts.findIndex((part) => part.agent?.id === agentId && part.state === 'later')
    if (joins >= 0 && (state === 'resting' || state === 'listening')) return t.sideCards.joins(joins + 1)
    const own = app.workspace?.conversations.find((one) => one.agentIds.length === 1 && one.agentIds[0] === agentId)
    const subject = state === 'done' ? (own?.title ?? t.botState.done) : role
    return (app.workspace && lineOf(app.workspace, agentId, state, subject)) || t.botState[state]
  }
  const happened = $derived(
    [
      // That someone answered is read in the conversation itself: only who was called is news here.
      ...conversation.messages.flatMap((message) =>
        message.agentId !== undefined && message.asked
          ? [{ key: message.id, at: message.at, agentId: message.agentId, text: t.sideCards.asked(app.agent(message.asked.agentId).name) }]
          : [],
      ),
      ...answered
        .filter((one) => one.conversationId === conversation.id)
        .map((one) => ({
          key: one.approval.id,
          at: one.answeredAt,
          agentId: one.agentId,
          // Who answered is said when it was someone else.
          text: `${[app.otherPerson(one.approval.by), t.answers[one.approval.answer ?? 'expired']].filter(Boolean).join(', ')}: ${targetOf(one.approval)}`,
        })),
    ]
      .toSorted((a, b) => b.at - a.at)
      .slice(0, SHOWN),
  )
</script>

{#snippet heading(title: string, id: string)}
  <h2 class="flex-1 text-16 font-semibold" {id}>{title}</h2>
{/snippet}

<!-- A flow where the person decides along the way. -->
{#if run?.steps.some((step) => step.agentId === undefined)}
  <MissionCard
    {run}
    onsee={() => {
      const answer = document.querySelector<HTMLElement>('main [data-safe]')
      answer?.scrollIntoView({ block: 'center' })
      answer?.focus()
    }}
  />
{/if}

<section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="present">
  <header class="flex items-center">
    {@render heading(t.sideCards.present, 'present')}
    {#if app.participates}<IconButton icon="plus" label={t.sideCards.call} look="field" size={36} iconSize={17} onclick={oncall} />{/if}
  </header>
  <ul>
    {#each agents as agent (agent.id)}
      {const state = $derived(app.stateOf(agent.id))}
      <li class="flex min-h-14 items-center gap-3">
        <Bot {agent} size={40} {state} />
        <span class="flex min-w-0 flex-1 flex-col">
          <a class="truncate leading-5 font-semibold" href={app.guest ? undefined : agentHref(agent.id)}>{agent.name}</a>
          <span class={['truncate text-13', STATE_TINTS[state]]}>{about(agent.id, state, agent.role)}</span>
        </span>
        {#if conversation.group && app.participates}
          <StopHere {conversation} {agent} onfail={(said) => (conversation.notice = said)} />
        {/if}
      </li>
    {/each}
  </ul>
</section>

{#if files.length > 0 || attached.length > 0}
  <section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="results">
    <header class="flex">{@render heading(t.sideCards.results, 'results')}</header>
    <ul>
      {#each files as file (file.path)}
        <li>
          <button type="button" class="flex min-h-13 w-full items-center gap-3 text-left" title={file.path} onclick={onreview}>
            <IconTile icon={more.fileText} tone="yellow" size={40} />
            <span class="min-w-0 flex-1 truncate font-semibold">{file.path.slice(file.path.lastIndexOf('/') + 1)}</span>
          </button>
        </li>
      {/each}
    </ul>
    <AttachmentList attachments={attached} {onremove} roomy />
  </section>
{/if}

{#if happened.length > 0}
  <section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="happened">
    <header class="flex">{@render heading(t.sideCards.happened, 'happened')}</header>
    <ul>
      {#each happened as one (one.key)}
        <li class="flex min-h-9 items-center gap-2 text-13">
          <span class="min-w-9 flex-none text-muted tabular-nums">{since(one.at, roughNow())}</span>
          <Bot agent={app.agent(one.agentId)} size={24} state="done" still />
          <span class="min-w-0 flex-1 truncate" title={one.text}>{one.text}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<!-- With everything shown, the changed lines and the files sent each have a card. -->
{#if app.advanced}
  {#if conversation.changes}
    <ChangesCard changes={conversation.changes} {...totals} onopen={onreview} />
  {/if}
  <AttachmentsCard attachments={conversation.attachments} {onadd} {onremove} />
{/if}
