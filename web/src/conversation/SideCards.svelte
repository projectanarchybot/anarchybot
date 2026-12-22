<script lang="ts">
  import { useApp } from '../lib/app.svelte'
  import { roughNow } from '../lib/clock.svelte'
  import type { ConversationView } from '../lib/conversation.svelte'
  import { since } from '../lib/format'
  import type { AnsweredRequest } from '../lib/protocol'
  import { agentHref } from '../lib/route'
  import { STATE_TINTS } from '../lib/state'
  import { t } from '../lib/page-texts'
  import Bot from '../ui/Bot.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import { more } from '../ui/moreIcons'

  /** Who is in the conversation, what came out of it and what happened in it. */
  type Props = { conversation: ConversationView; oncall: () => void }
  let { conversation, oncall }: Props = $props()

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
  // Who sees all of it has the changes, with their lines, in their own card.
  const results = $derived(app.advanced ? [] : (conversation.changes?.files ?? []))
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
          text: `${[app.otherPerson(one.approval.by), t.answers[one.approval.answer ?? 'expired']].filter(Boolean).join(', ')}: ${one.approval.target}`,
        })),
    ]
      .toSorted((a, b) => b.at - a.at)
      .slice(0, SHOWN),
  )
</script>

{#snippet heading(title: string, id: string)}
  <h2 class="flex-1 text-13 font-medium text-muted" {id}>{title}</h2>
{/snippet}

<section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="present">
  <header class="flex items-center">
    {@render heading(t.sideCards.present, 'present')}
    {#if app.participates}<IconButton icon="plus" label={t.sideCards.call} look="field" size={32} iconSize={16} onclick={oncall} />{/if}
  </header>
  <ul>
    {#each agents as agent (agent.id)}
      {const state = $derived(app.stateOf(agent.id))}
      <li class="flex min-h-14 items-center gap-3">
        <Bot {agent} size={40} {state} />
        <span class="flex min-w-0 flex-1 flex-col">
          <a class="truncate leading-5 font-semibold" href={agentHref(agent.id)}>{agent.name}</a>
          <span class={['truncate text-13', STATE_TINTS[state]]}>
            {state === 'resting' ? agent.role : t.botState[state]}
          </span>
        </span>
      </li>
    {/each}
  </ul>
</section>

{#if results.length > 0}
  <section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="results">
    <header class="flex">{@render heading(t.sideCards.results, 'results')}</header>
    <ul>
      {#each results as file (file.path)}
        <li class="flex min-h-11 items-center gap-2.5">
          <Icon name={more.fileText} size={18} class="text-muted" />
          <span class="min-w-0 flex-1 truncate" title={file.path}>{file.path.slice(file.path.lastIndexOf('/') + 1)}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if happened.length > 0}
  <section class="flex flex-none flex-col gap-1 rounded-3xl surface p-4" aria-labelledby="happened">
    <header class="flex">{@render heading(t.sideCards.happened, 'happened')}</header>
    <ul>
      {#each happened as one (one.key)}
        <li class="flex min-h-9 items-center gap-2 text-13">
          <span class="flex-none text-muted tabular-nums">{since(one.at, roughNow())}</span>
          <Bot agent={app.agent(one.agentId)} size={24} />
          <span class="min-w-0 flex-1 truncate" title={one.text}>{one.text}</span>
        </li>
      {/each}
    </ul>
  </section>
{/if}
