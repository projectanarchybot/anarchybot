<script lang="ts">
  import ActivityPill from '../conversation/ActivityPill.svelte'
  import LinkPill from '../conversation/LinkPill.svelte'
  import { narrow, useApp, wide } from '../lib/app.svelte'
  import { now } from '../lib/clock.svelte'
  import { dayTitle } from '../lib/format'
  import { latest } from '../lib/latest.svelte'
  import type { Routine, Workspace } from '../lib/protocol'
  import { t } from '../lib/page-texts'
  import { remembered } from '../lib/storage'
  import RequestCard from '../requests/RequestCard.svelte'
  import Tabs from '../Tabs.svelte'
  import IconButton from '../ui/IconButton.svelte'
  import AskBox from './AskBox.svelte'
  import { today } from './day'
  import DayList from './DayList.svelte'

  /** Home of the simple screens: the day of the person. */
  type Props = { workspace: Workspace }
  let { workspace }: Props = $props()

  const app = useApp()

  const ROUTINES_KEPT = 'anarchy.routines'
  /** What this device saw last, shown while the server is asked. */
  function kept(): Routine[] {
    try {
      return JSON.parse(remembered.read(ROUTINES_KEPT) ?? '[]') as Routine[]
    } catch {
      return []
    }
  }
  const before = kept()
  const asked = latest(() => {
    void workspace.routinesRev
    return () => app.ask({ type: 'routines' })
  })
  const routines = $derived(asked.value?.list ?? before)
  $effect(() => {
    if (asked.value) remembered.write(ROUTINES_KEPT, JSON.stringify(asked.value.list))
  })

  // Another one each minute, which is as often as a line of the day can change.
  const minute = $derived(Math.floor(now() / 60_000) * 60_000)
  const working = $derived(workspace.live.filter((one) => one.activity.state === 'working'))
  const day = $derived(today(routines, workspace.conversations, new Set(working.map((one) => one.conversationId)), minute))
  const empty = $derived(day.ended.length + day.coming.length + working.length === 0)
  const greeting = $derived(t.home.greeting(new Date(minute).getHours(), app.mode?.callsMe ?? ''))
  const subtitle = $derived(`${dayTitle(minute)}. ${t.home.summary(day.coming.length, app.requestsWaiting)}`)
</script>

{#snippet waiting()}
  {#if workspace.requests.length > 0}
    <section class="flex flex-col gap-3" aria-label={t.home.waiting}>
      {#each workspace.requests as request, index (request.approval.id)}
        <RequestCard {request} first={index === 0} />
      {/each}
    </section>
  {/if}
{/snippet}

{#snippet box()}
  {#if app.assistant && app.participates}
    <AskBox assistant={app.assistant} subjects={app.mode?.subjects ?? []} suggests={!narrow.current || empty} />
  {/if}
{/snippet}

<div class="flex h-full min-w-0 flex-1 gap-3 max-mid:flex-col max-mid:gap-0">
  <main class="flex min-h-0 min-w-0 flex-1 flex-col mid:overflow-hidden mid:rounded-[24px] mid:surface">
    <div class="flex min-h-0 flex-1 flex-col gap-5.5 overflow-y-auto px-11 pt-10 pb-6 max-mid:gap-4 max-mid:px-4 max-mid:pt-4 max-mid:pb-3">
      <header class="flex flex-none items-start gap-3">
        <div class="flex min-w-0 flex-1 flex-col gap-1">
          <h1 class="text-34 font-semibold max-mid:text-28">{greeting}</h1>
          <p class="text-16 text-muted max-mid:text-14">{subtitle}</p>
        </div>
        {#if narrow.current}
          <span class="flex rounded-full surface"><IconButton icon="search" label={t.openSearch} size={44} onclick={() => (app.searching = true)} /></span>
        {/if}
      </header>

      <LinkPill />
      {#if !narrow.current}{@render box()}{/if}
      {#if !wide.current}{@render waiting()}{/if}

      <section class="flex flex-none flex-col gap-2 max-mid:rounded-[24px] max-mid:surface max-mid:px-3.5 max-mid:py-2" aria-labelledby="day">
        <h2 class="flex h-8 items-center text-16 font-semibold" id="day">{t.home.day}</h2>
        {#if empty}
          <p class="py-2 text-16 text-muted">{t.home.empty}</p>
        {:else}
          <DayList ended={day.ended} coming={day.coming}>
            {#snippet doing()}
              {#each working as { conversationId, activity } (`${conversationId} ${activity.agentId}`)}
                <li class="py-2"><ActivityPill {conversationId} {activity} /></li>
              {/each}
            {/snippet}
          </DayList>
        {/if}
      </section>
    </div>
    {#if narrow.current}<div class="flex-none px-4 pt-2">{@render box()}</div>{/if}
  </main>
  {#if wide.current && workspace.requests.length > 0}
    <aside class="flex w-90 flex-none flex-col gap-3 overflow-y-auto">{@render waiting()}</aside>
  {/if}
  {#if narrow.current}<Tabs />{/if}
</div>
