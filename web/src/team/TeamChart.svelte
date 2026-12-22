<script lang="ts">
  import TeamFields from '../agents/TeamFields.svelte'
  import { atWork, calls } from '../lib/agents'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { list } from '../lib/format'
  import type { Agent, Handoff, Profile, RunStatus, Teamwork, Workspace } from '../lib/protocol'
  import { why } from '../lib/refusal'
  import { agentHref, conversationHref, newAgentHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import SectionPage from '../SectionPage.svelte'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import Alert from '../ui/Alert.svelte'
  import Button from '../ui/Button.svelte'
  import Icon from '../ui/Icon.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Tag from '../ui/Tag.svelte'
  import AssembleButton from './AssembleButton.svelte'
  import ViewSwitch from './ViewSwitch.svelte'
  import { more } from '../ui/moreIcons'

  /** Who can ask whom, and what was passed on today. */
  type Props = { workspace: Workspace; agents: Agent[] }
  let { workspace, agents }: Props = $props()

  const app = useApp()

  let chosen = $state<string>()
  let profile = $state.raw<Profile>()
  let handoffs = $state.raw<Handoff[]>([])
  let failure = $state<string>()

  // Those who pass work on answer to the person; the others hang below them.
  const leads = $derived(agents.filter((agent) => agent.team?.delegates))
  const rows = $derived(
    (leads.length === 0 ? [agents] : [leads, agents.filter((agent) => !leads.includes(agent))]).filter((row) => row.length > 0),
  )
  const selected = $derived(agents.find((agent) => agent.id === chosen) ?? leads[0] ?? agents[0])
  const selectedId = $derived(selected?.id)

  const statusWords: Record<RunStatus, string> = { ...t.routinesPage.status, running: t.stepStatus.running, done: t.team.ready }
  const TONES = { queued: 'blue', running: 'green', waiting: 'orange', done: 'field', stopped: 'field', failed: 'red', limit: 'red', paused: 'orange' } as const

  function load(agentId: string) {
    app.ask({ type: 'profile', agentId }).then(
      (found) => agentId === selectedId && (profile = found),
      (error: unknown) => (failure = why(error)),
    )
  }

  $effect(() => {
    profile = undefined
    if (selectedId !== undefined) load(selectedId)
  })

  $effect(() => {
    // Asked again when someone starts, ends or waits.
    void [workspace.live, workspace.requests]
    app.ask({ type: 'handoffs', since: new Date().setHours(0, 0, 0, 0) }).then(
      (found) => (handoffs = found),
      (error: unknown) => (failure = why(error)),
    )
  })

  function save(agentId: string, team: Teamwork) {
    if (!profile) return
    // Shown at once: the server takes the changes in the order they are sent.
    profile = { ...profile, team }
    failure = undefined
    app.ask({ type: 'updateAgent', agentId, profile }).catch((error: unknown) => {
      failure = why(error)
      load(agentId)
    })
  }

  function stateOf(agentId: string) {
    if (workspace.requests.some((request) => request.agentId === agentId)) return { dot: 'bg-orange', words: t.agentState.waiting }
    if (atWork(workspace, agentId)) return { dot: 'bg-green', words: t.agentState.working }
    return undefined
  }

  const namesOf = (those: Agent[]) => list(those.map((agent) => agent.name))
  const calledBy = (agent: Agent) => agents.filter((other) => other.id !== agent.id && calls(agent, other.id))

  async function openHandoff({ conversationId, projectId }: Handoff) {
    // A refusal is already logged by the connection, and there is nowhere to go.
    await app.changeProject(projectId).then(
      () => (location.hash = conversationHref(conversationId)),
      () => {},
    )
  }
</script>

{#snippet inside(agent: Agent)}
  {const state = $derived(stateOf(agent.id))}
  {const reach = $derived(calledBy(agent))}
  <AgentBadge {agent} size={44} />
  <span class="flex min-w-0 flex-1 flex-col text-left">
    <span class="truncate font-semibold">{agent.name}</span>
    <span class="truncate text-12 text-muted">{agent.role}</span>
    {#if reach.length > 0}<span class="sr-only">{t.team.mayCall(namesOf(reach))}</span>{/if}
  </span>
  {#if state}
    <span class={['size-2 flex-none rounded-full', state.dot]} aria-hidden="true"></span>
    <span class="sr-only">{state.words}</span>
  {/if}
{/snippet}

{#snippet details(agent: Agent)}
  {const callers = $derived(agents.filter((other) => other.id !== agent.id && calls(other, agent.id)))}
  <div class="flex items-center gap-3">
    <AgentBadge {agent} size={44} />
    <div class="min-w-0">
      <h2 class="truncate text-18 font-semibold">{agent.name}</h2>
      <p class="text-13 text-muted">
        {agent.team?.delegates || callers.length === 0 ? t.team.answersYou : t.team.answersTo(namesOf(callers))}
      </p>
    </div>
  </div>
  {#if profile}
    <TeamFields team={profile.team} others={agents.filter((other) => other.id !== agent.id)} onchange={(team) => save(agent.id, team)} />
  {/if}
  <span class="flex-1"></span>
  <Button class="h-10 flex-none px-4.5" onclick={() => (location.hash = agentHref(agent.id))}>{t.team.open(agent.name)}</Button>
{/snippet}

<SectionPage title={t.agents}>
  {#snippet aside()}
    {#if !narrow.current}
      <ViewSwitch view="chart" />
      <AssembleButton />
      {#if app.participates}
        <Button look="strong" class="flex h-10 items-center gap-2 px-4.5" onclick={() => (location.hash = newAgentHref())}>
          <Icon name="plus" />{t.form.newAgent}
        </Button>
      {/if}
    {:else if app.participates}
      <IconButton icon="plus" label={t.form.newAgent} look="strong" size={44} href={newAgentHref()} />
    {/if}
  {/snippet}

  <div class="flex flex-col gap-8 max-mid:gap-3">
    {#if narrow.current}
      <ViewSwitch view="chart" fill />
      <AssembleButton />
    {/if}
    {#if failure !== undefined}<Alert>{failure}</Alert>{/if}

    {#if agents.length === 0}
      <p class="text-muted">{t.form.noAgents}</p>
    {:else if narrow.current}
      <ul class="flex flex-col gap-2.5">
        {#each rows.flat() as agent (agent.id)}
          <li><a class="flex items-center gap-3 rounded-[20px] surface p-3" href={agentHref(agent.id)}>{@render inside(agent)}</a></li>
        {/each}
      </ul>
    {:else}
      <div class="flex flex-none flex-col items-center overflow-x-auto px-1 py-2">
        <p class="flex h-14 w-37 items-center justify-center gap-2.5 rounded-full bg-strong text-15 font-semibold text-on-strong">
          <Icon name={more.user} />{t.you}
        </p>
        {#each rows as row, level (level)}
          <span class="h-9 w-px bg-outline" aria-hidden="true"></span>
          <ul class="branches flex w-full justify-center">
            {#each row as agent (agent.id)}
              <li class="flex max-w-66 min-w-48 flex-1 justify-center px-3.5">
                <button
                  type="button"
                  class={[
                    'flex w-full items-center gap-3 rounded-[20px] bg-card p-3 shadow-[0_2px_8px_#0000001a]',
                    agent.id === selectedId ? 'border-2 border-blue' : 'border border-line',
                  ]}
                  aria-pressed={agent.id === selectedId}
                  onclick={() => (chosen = agent.id)}
                >
                  {@render inside(agent)}
                </button>
              </li>
            {/each}
          </ul>
        {/each}
      </div>
    {/if}

    <section class="card flex-none" aria-labelledby="handoffs">
      <div class="flex items-center gap-3">
        <h2 class="flex-1 text-16 font-semibold" id="handoffs">{t.team.handoffs}</h2>
        <span class="text-13 text-muted">{t.team.tasks(handoffs.length)}</span>
      </div>
      {#if handoffs.length === 0}
        <p class="text-muted">{t.team.noHandoffs}</p>
      {:else}
        <ul class="flex flex-col gap-1">
          {#each handoffs as handoff, index (index)}
            {const from = $derived(app.agent(handoff.from))}
            {const to = $derived(app.agent(handoff.to))}
            <li>
              <button type="button" class="flex min-h-11 w-full items-center gap-2.5 rounded-xl text-left" onclick={() => openHandoff(handoff)}>
                <span class="sr-only">{t.team.fromTo(from.name, to.name)}</span>
                <AgentBadge agent={from} size={28} />
                <Icon name={more.arrowRight} class="flex-none text-muted" />
                <AgentBadge agent={to} size={28} />
                <span class="min-w-0 flex-1 truncate">{handoff.task}</span>
                <Tag tone={TONES[handoff.status]}>{statusWords[handoff.status]}</Tag>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    {#if !narrow.current && !wide.current && selected}
      <section class="card flex-none">{@render details(selected)}</section>
    {/if}
  </div>
</SectionPage>

{#if wide.current && selected}
  <aside class="flex w-80 flex-none flex-col gap-4 overflow-y-auto rounded-[24px] surface p-5">{@render details(selected)}</aside>
{/if}

<style>
  /* The line that reaches each one of a row from the line above it. */
  .branches > li {
    position: relative;
    padding-top: 36px;
  }

  .branches > li::before,
  .branches > li::after {
    position: absolute;
    top: 0;
    background: var(--outline);
    content: '';
  }

  .branches > li::before {
    right: 0;
    left: 0;
    height: 1px;
  }

  .branches > li::after {
    left: 50%;
    width: 1px;
    height: 36px;
  }

  .branches > li:first-child::before {
    left: 50%;
  }

  .branches > li:last-child::before {
    right: 50%;
  }

  .branches > li:only-child::before {
    display: none;
  }
</style>
