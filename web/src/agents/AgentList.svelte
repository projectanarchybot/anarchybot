<script lang="ts">
  import { narrow, useApp } from '../lib/app.svelte'
  import { doing } from '../conversation/describe'
  import { atWork } from '../lib/agents'
  import { now } from '../lib/clock.svelte'
  import { since, stopwatch } from '../lib/format'
  import type { Agent, Workspace } from '../lib/protocol'
  import { agentHref, newAgentHref } from '../lib/route'
  import { t } from '../lib/page-texts'
  import KindSwitch from '../KindSwitch.svelte'
  import Tabs from '../shell/Tabs.svelte'
  import AssembleButton from '../team/AssembleButton.svelte'
  import ViewSwitch from '../team/ViewSwitch.svelte'
  import Bot from '../ui/Bot.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import Pill from '../ui/Pill.svelte'

  type Props = { workspace: Workspace; agents: Agent[]; selected?: string }
  let { workspace, agents, selected }: Props = $props()

  const app = useApp()

  /** On a phone the list is the whole screen. */
  const tag = $derived(narrow.current ? 'main' : 'section')
</script>

<div class="flex min-h-0 flex-col max-mid:h-full max-mid:w-full mid:w-68 mid:flex-none">
  <svelte:element this={tag} class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-y-auto max-mid:px-4 max-mid:pt-2 max-mid:pb-2">
    <header class="flex flex-none items-center">
      <h1 class="flex-1 text-22 font-semibold">{t.agents}</h1>
      {#if app.participates}<IconButton icon="plus" label={t.form.newAgent} look="strong" size={narrow.current ? 44 : 40} href={newAgentHref()} />{/if}
    </header>
    <KindSwitch {workspace} fill />
    <ViewSwitch view="list" fill />
    <AssembleButton />
    {#if agents.length === 0}
      <p class="text-muted">{t.form.noAgents}</p>
    {/if}
    <ul class="flex flex-col gap-2.5">
      {#each agents as agent (agent.id)}
        {const working = $derived(atWork(workspace, agent.id))}
        {const current = $derived(agent.id === selected)}
        <li>
          <a href={agentHref(agent.id)} class={['block rounded-full', current && 'outline-2 -outline-offset-2 outline-ink']} aria-current={current ? 'page' : undefined}>
            {#if working}
              <Pill lit title={agent.name} detail={working.step ? doing(working.step) : (working.title ?? t.agentState.working)}>
                {#snippet lead()}<Bot {agent} size={40} state={app.stateOf(agent.id)} />{/snippet}
                {#snippet end()}
                  <span class="pr-1 text-[calc(17px*var(--letters,1))] font-medium text-pill-green tabular-nums">{stopwatch(now() - working.since)}</span>
                {/snippet}
              </Pill>
            {:else}
              <span class="flex h-16 items-center gap-3 rounded-full surface px-3">
                <Bot {agent} size={40} state={app.stateOf(agent.id)} />
                <span class="flex min-w-0 flex-col">
                  <span class="truncate leading-5 font-semibold">{agent.name}</span>
                  <span class="truncate text-12 text-muted">
                    {agent.freeSince === undefined ? t.form.free : t.form.freeSince(since(agent.freeSince, now()))}
                  </span>
                </span>
              </span>
            {/if}
          </a>
        </li>
      {/each}
    </ul>
  </svelte:element>
  {#if narrow.current}<Tabs />{/if}
</div>
