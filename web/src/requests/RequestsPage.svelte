<script lang="ts">
  import { tick } from 'svelte'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { minutesSince } from '../lib/format'
  import type { AnsweredRequest, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import Tabs from '../Tabs.svelte'
  import AgentBadge from '../ui/AgentBadge.svelte'
  import IconTile from '../ui/IconTile.svelte'
  import Pill from '../ui/Pill.svelte'
  import Segmented from '../ui/Segmented.svelte'
  import AnsweredList from './AnsweredList.svelte'
  import RequestCard from './RequestCard.svelte'

  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  let filter = $state<'all' | 'project'>('all')
  let answered = $state.raw<AnsweredRequest[]>([])
  let heading = $state<HTMLElement>()
  let list = $state<HTMLElement>()

  const shown = $derived(workspace.requests.filter((one) => filter === 'all' || one.projectId === workspace.project?.id))
  const title = $derived(t.requestsPage.title(shown.length))
  const pending = $derived(workspace.requests.map((one) => one.approval.id).join())

  // What was answered grows whenever something stops waiting, here or in another tab.
  $effect(() => {
    void pending
    app.ask({ type: 'answered' }).then(
      (latest) => (answered = latest),
      () => {},
    )
  })

  // A card that leaves with the focus on it hands the focus to what took its place.
  $effect.pre(() => {
    void shown
    const cards = [...(list?.querySelectorAll('article') ?? [])]
    const at = cards.findIndex((card) => card.contains(document.activeElement))
    if (at < 0) return
    void tick().then(() => {
      if (list?.contains(document.activeElement)) return
      const left = list?.querySelectorAll('article') ?? []
      const next = left[Math.min(at, left.length - 1)]?.querySelector('button')
      ;(next ?? heading)?.focus()
    })
  })
</script>

<div class="flex min-h-0 min-w-0 flex-1 flex-col max-mid:h-full">
  <main class="flex min-h-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <header class="flex flex-none flex-wrap items-center gap-3.5 px-8 py-6 max-mid:px-4 max-mid:py-3">
      <div class="min-w-0 flex-1">
        <h1 class="text-28 font-semibold text-balance max-mid:text-22" tabindex="-1" bind:this={heading}>{title}</h1>
        {#if !narrow.current && shown.length > 0}<p class="text-muted">{t.requestsPage.stopped}</p>{/if}
      </div>
      <Segmented
        label={t.requestsPage.filter}
        fill={narrow.current}
        options={[
          { value: 'all', label: t.requestsPage.everywhere },
          { value: 'project', label: t.requestsPage.here },
        ]}
        bind:value={filter}
      />
    </header>
    <p class="sr-only" role="status">{title}</p>

    <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto px-8 pb-8 max-mid:gap-3 max-mid:px-4 max-mid:pb-2" bind:this={list}>
      {#each shown as request, index (request.approval.id)}
        <RequestCard {request} first={index === 0} />
      {:else}
        <div class="flex flex-col items-start gap-3 rounded-[26px] border border-line bg-card p-6">
          <IconTile icon="inbox" tone="green" size={44} />
          <p class="text-muted">{t.requestsPage.emptyText}</p>
        </div>
      {/each}
      {#if !wide.current && answered.length > 0}<AnsweredList {answered} />{/if}
    </div>
  </main>
  {#if narrow.current}<Tabs />{/if}
</div>

{#if wide.current}
  <div class="flex min-h-0 w-80 flex-none flex-col gap-3 overflow-y-auto">
    {#each shown as request (request.approval.id)}
      {const agent = $derived(app.agent(request.agentId))}
      <Pill top={t.requestsPage.waitingFor} bottom={t.pill.waiting(agent.name)}>
        {#snippet lead()}<AgentBadge {agent} size={40} />{/snippet}
        {#snippet end()}
          <span class="pr-2 text-[17px] font-medium text-pill-orange tabular-nums">
            {t.minutes(minutesSince(request.at, now()))}
          </span>
        {/snippet}
      </Pill>
    {/each}
    {#if answered.length > 0}<AnsweredList {answered} />{/if}
  </div>
{/if}
